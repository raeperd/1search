// Self-contained JSON encoder and decoder for the bundled Lua 5.4 binary.
// Exposed as _sys.json_decode(str [, keep_null]), _sys.json_encode(val [, pretty]),
// and _sys.json_null. Zero external dependencies.

#include <errno.h>
#include <limits.h>
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <xlocale.h>

#include "lauxlib.h"
#include "lua.h"

#define MAX_JSON_DEPTH 256
#define INLINE_ENCODE_CAP 4096
#define INLINE_DECODE_CAP 512

static const char json_null_sentinel = 0;

typedef struct {
    const char *ptr;
    size_t len;
    lua_Integer slot;
} KeyEntry;

// Small GC-guarded userdata holding heap allocations so any Lua longjmp (e.g. OOM)
// cannot leak memory. Freed eagerly before normal return or explicit lua_error.
typedef struct {
    char *buf;
    KeyEntry *keys;
} JsonGuard;

static void json_guard_free(JsonGuard *g) {
    free(g->buf);
    g->buf = NULL;
    free(g->keys);
    g->keys = NULL;
}

static int json_guard_gc(lua_State *L) {
    JsonGuard *g = (JsonGuard *)lua_touserdata(L, 1);
    if (g) json_guard_free(g);
    return 0;
}

static JsonGuard *push_guard(lua_State *L) {
    JsonGuard *g = (JsonGuard *)lua_newuserdatauv(L, sizeof(JsonGuard), 0);
    g->buf = NULL;
    g->keys = NULL;
    lua_pushvalue(L, lua_upvalueindex(1));
    lua_setmetatable(L, -2);
    return g;
}

// Growable byte buffer starting on a C stack inline buffer and spilling to heap via JsonGuard.
typedef struct {
    char *data;
    size_t len;
    size_t cap;
    char *inline_buf;
    char **heap_slot;
} JsonBuf;

static void buf_init(JsonBuf *b, char *inline_buf, size_t inline_cap, char **heap_slot) {
    b->data = inline_buf;
    b->len = 0;
    b->cap = inline_cap;
    b->inline_buf = inline_buf;
    b->heap_slot = heap_slot;
}

static bool buf_reserve(JsonBuf *b, size_t extra) {
    if (extra > SIZE_MAX - b->len) return false;
    size_t need = b->len + extra;
    if (need <= b->cap) return true;
    size_t new_cap = b->cap ? b->cap : 256;
    while (new_cap < need) {
        if (new_cap > SIZE_MAX / 2) {
            new_cap = need;
            break;
        }
        new_cap *= 2;
    }
    char *p;
    if (b->data == b->inline_buf) {
        p = (char *)malloc(new_cap);
        if (!p) return false;
        if (b->len > 0) memcpy(p, b->inline_buf, b->len);
    } else {
        p = (char *)realloc(b->data, new_cap);
        if (!p) return false;
    }
    b->data = p;
    b->cap = new_cap;
    *b->heap_slot = p;
    return true;
}

static bool buf_putc(JsonBuf *b, char c) {
    if (b->len == b->cap && !buf_reserve(b, 1)) return false;
    b->data[b->len++] = c;
    return true;
}

static bool buf_put(JsonBuf *b, const char *s, size_t n) {
    if (n == 0) return true;
    if (n > b->cap - b->len && !buf_reserve(b, n)) return false;
    memcpy(b->data + b->len, s, n);
    b->len += n;
    return true;
}

static bool buf_indent(JsonBuf *b, int depth) {
    static const char spaces[] =
        "                                                                ";
    size_t n = (size_t)depth * 2;
    if (!buf_reserve(b, 1 + n)) return false;
    b->data[b->len++] = '\n';
    while (n > 0) {
        size_t chunk = n > (sizeof(spaces) - 1) ? (sizeof(spaces) - 1) : n;
        memcpy(b->data + b->len, spaces, chunk);
        b->len += chunk;
        n -= chunk;
    }
    return true;
}

// ---------- Encoder ----------

typedef struct {
    lua_State *L;
    JsonGuard *guard;
    JsonBuf buf;
    KeyEntry *keys;
    size_t keys_len;
    size_t keys_cap;
    int keys_tbl_idx;
    bool pretty;
    const void *ancestors[MAX_JSON_DEPTH];
    char err[128];
} Encoder;

static bool enc_fail(Encoder *e, const char *msg) {
    snprintf(e->err, sizeof(e->err), "%s", msg);
    return false;
}

static bool enc_oom(Encoder *e) {
    return enc_fail(e, "out of memory while encoding JSON");
}

static bool enc_push_key(Encoder *e, const char *ptr, size_t len, lua_Integer slot) {
    if (e->keys_len == e->keys_cap) {
        size_t new_cap = e->keys_cap ? e->keys_cap * 2 : 32;
        if (new_cap < e->keys_cap || new_cap > SIZE_MAX / sizeof(KeyEntry)) return enc_oom(e);
        KeyEntry *p = (KeyEntry *)realloc(e->keys, new_cap * sizeof(KeyEntry));
        if (!p) return enc_oom(e);
        e->keys = p;
        e->keys_cap = new_cap;
        e->guard->keys = p;
    }
    e->keys[e->keys_len].ptr = ptr;
    e->keys[e->keys_len].len = len;
    e->keys[e->keys_len].slot = slot;
    e->keys_len++;
    return true;
}

static int cmp_key_entry(const void *a, const void *b) {
    const KeyEntry *ka = (const KeyEntry *)a;
    const KeyEntry *kb = (const KeyEntry *)b;
    size_t min_len = ka->len < kb->len ? ka->len : kb->len;
    int cmp = min_len ? memcmp(ka->ptr, kb->ptr, min_len) : 0;
    if (cmp != 0) return cmp;
    if (ka->len < kb->len) return -1;
    if (ka->len > kb->len) return 1;
    return 0;
}

static bool enc_string(Encoder *e, const char *s, size_t len) {
    static const char hex[] = "0123456789abcdef";
    if (!buf_putc(&e->buf, '"')) return enc_oom(e);
    size_t chunk_start = 0;
    for (size_t i = 0; i < len; i++) {
        unsigned char c = (unsigned char)s[i];
        if (c >= 0x20 && c != '"' && c != '\\') continue;
        if (i > chunk_start && !buf_put(&e->buf, s + chunk_start, i - chunk_start)) {
            return enc_oom(e);
        }
        switch (c) {
            case '"':  if (!buf_put(&e->buf, "\\\"", 2)) return enc_oom(e); break;
            case '\\': if (!buf_put(&e->buf, "\\\\", 2)) return enc_oom(e); break;
            case '\b': if (!buf_put(&e->buf, "\\b", 2)) return enc_oom(e); break;
            case '\f': if (!buf_put(&e->buf, "\\f", 2)) return enc_oom(e); break;
            case '\n': if (!buf_put(&e->buf, "\\n", 2)) return enc_oom(e); break;
            case '\r': if (!buf_put(&e->buf, "\\r", 2)) return enc_oom(e); break;
            case '\t': if (!buf_put(&e->buf, "\\t", 2)) return enc_oom(e); break;
            default: {
                char esc[6] = { '\\', 'u', '0', '0', hex[(c >> 4) & 0xF], hex[c & 0xF] };
                if (!buf_put(&e->buf, esc, 6)) return enc_oom(e);
                break;
            }
        }
        chunk_start = i + 1;
    }
    if (len > chunk_start && !buf_put(&e->buf, s + chunk_start, len - chunk_start)) {
        return enc_oom(e);
    }
    if (!buf_putc(&e->buf, '"')) return enc_oom(e);
    return true;
}

static bool enc_value(Encoder *e, int idx, int depth);

static bool enc_table(Encoder *e, int idx, int depth) {
    lua_State *L = e->L;
    idx = lua_absindex(L, idx);
    if (depth >= MAX_JSON_DEPTH) {
        return enc_fail(e, "JSON nesting depth exceeded");
    }
    const void *ptr = lua_topointer(L, idx);
    for (int i = 0; i < depth; i++) {
        if (e->ancestors[i] == ptr) {
            return enc_fail(e, "cannot encode circular table as JSON");
        }
    }
    if (!lua_checkstack(L, 6)) {
        return enc_fail(e, "Lua stack overflow while encoding JSON");
    }
    e->ancestors[depth] = ptr;

    size_t keys_base = e->keys_len;
    size_t count = 0;
    lua_Integer max_i = 0;
    bool all_int = true;
    bool all_str = true;

    lua_pushnil(L);
    while (lua_next(L, idx) != 0) {
        count++;
        int kt = lua_type(L, -2);
        if (kt == LUA_TNUMBER && lua_isinteger(L, -2)) {
            lua_Integer k = lua_tointeger(L, -2);
            if (k >= 1) {
                if (k > max_i) max_i = k;
                all_str = false;
            } else {
                all_int = false;
                all_str = false;
            }
        } else if (kt == LUA_TSTRING) {
            all_int = false;
            if (all_str) {
                size_t klen = 0;
                const char *kstr = lua_tolstring(L, -2, &klen);
                if (e->keys_len >= (size_t)LUA_MAXINTEGER) {
                    lua_pop(L, 2);
                    e->keys_len = keys_base;
                    return enc_oom(e);
                }
                lua_Integer slot = (lua_Integer)(e->keys_len + 1);
                if (!enc_push_key(e, kstr, klen, slot)) {
                    lua_pop(L, 2);
                    e->keys_len = keys_base;
                    return false;
                }
                // Root the key TString in a private table so no GC finalizer can free it
                // and lookup can reuse the exact TString without re-allocating.
                lua_pushvalue(L, -2);
                lua_rawseti(L, e->keys_tbl_idx, slot);
            }
        } else {
            all_int = false;
            all_str = false;
        }
        lua_pop(L, 1);
        if (!all_int && !all_str) {
            lua_pop(L, 1);
            e->keys_len = keys_base;
            return enc_fail(e, "cannot encode table with mixed or sparse keys as JSON");
        }
    }

    if (count == 0) {
        e->keys_len = keys_base;
        return buf_put(&e->buf, "[]", 2) ? true : enc_oom(e);
    }

    if (all_int && (uint64_t)max_i == (uint64_t)count) {
        e->keys_len = keys_base;
        if (!buf_putc(&e->buf, '[')) return enc_oom(e);
        for (size_t i = 1; i <= count; i++) {
            if (i > 1 && !buf_putc(&e->buf, ',')) return enc_oom(e);
            if (e->pretty && !buf_indent(&e->buf, depth + 1)) return enc_oom(e);
            lua_rawgeti(L, idx, (lua_Integer)i);
            bool ok = enc_value(e, -1, depth + 1);
            lua_pop(L, 1);
            if (!ok) return false;
        }
        if (e->pretty && !buf_indent(&e->buf, depth)) return enc_oom(e);
        return buf_putc(&e->buf, ']') ? true : enc_oom(e);
    }

    if (all_str) {
        if (count > 1) {
            qsort(e->keys + keys_base, count, sizeof(KeyEntry), cmp_key_entry);
        }
        if (!buf_putc(&e->buf, '{')) {
            e->keys_len = keys_base;
            return enc_oom(e);
        }
        for (size_t i = 0; i < count; i++) {
            if (i > 0 && !buf_putc(&e->buf, ',')) {
                e->keys_len = keys_base;
                return enc_oom(e);
            }
            if (e->pretty && !buf_indent(&e->buf, depth + 1)) {
                e->keys_len = keys_base;
                return enc_oom(e);
            }
            // Re-index e->keys each iteration since recursive calls may realloc e->keys.
            KeyEntry k = e->keys[keys_base + i];
            if (!enc_string(e, k.ptr, k.len)) {
                e->keys_len = keys_base;
                return false;
            }
            if (e->pretty) {
                if (!buf_put(&e->buf, ": ", 2)) {
                    e->keys_len = keys_base;
                    return enc_oom(e);
                }
            } else {
                if (!buf_putc(&e->buf, ':')) {
                    e->keys_len = keys_base;
                    return enc_oom(e);
                }
            }
            lua_rawgeti(L, e->keys_tbl_idx, k.slot);
            lua_rawget(L, idx);
            bool ok = enc_value(e, -1, depth + 1);
            lua_pop(L, 1);
            if (!ok) {
                e->keys_len = keys_base;
                return false;
            }
        }
        e->keys_len = keys_base;
        if (e->pretty && !buf_indent(&e->buf, depth)) return enc_oom(e);
        return buf_putc(&e->buf, '}') ? true : enc_oom(e);
    }

    e->keys_len = keys_base;
    return enc_fail(e, "cannot encode table with mixed or sparse keys as JSON");
}

static bool enc_value(Encoder *e, int idx, int depth) {
    lua_State *L = e->L;
    int t = lua_type(L, idx);
    switch (t) {
        case LUA_TNONE:
        case LUA_TNIL:
            return buf_put(&e->buf, "null", 4) ? true : enc_oom(e);
        case LUA_TLIGHTUSERDATA:
            if (lua_touserdata(L, idx) == &json_null_sentinel) {
                return buf_put(&e->buf, "null", 4) ? true : enc_oom(e);
            }
            return enc_fail(e, "cannot encode userdata as JSON");
        case LUA_TBOOLEAN:
            return (lua_toboolean(L, idx) ? buf_put(&e->buf, "true", 4) : buf_put(&e->buf, "false", 5))
                ? true : enc_oom(e);
        case LUA_TNUMBER: {
            char tmp[64];
            int n;
            if (lua_isinteger(L, idx)) {
                n = snprintf(tmp, sizeof(tmp), "%lld", (long long)lua_tointeger(L, idx));
            } else {
                double d = (double)lua_tonumber(L, idx);
                if (!isfinite(d)) {
                    return enc_fail(e, "cannot encode non-finite number as JSON");
                }
                if (d == 0.0) d = 0.0; // normalize -0.0
                n = snprintf_l(tmp, sizeof(tmp), NULL, "%.15g", d);
                if (n <= 0 || (size_t)n >= sizeof(tmp) || strtod_l(tmp, NULL, NULL) != d) {
                    n = snprintf_l(tmp, sizeof(tmp), NULL, "%.17g", d);
                }
            }
            if (n <= 0 || (size_t)n >= sizeof(tmp)) {
                return enc_fail(e, "failed to format number as JSON");
            }
            return buf_put(&e->buf, tmp, (size_t)n) ? true : enc_oom(e);
        }
        case LUA_TSTRING: {
            size_t len = 0;
            const char *s = lua_tolstring(L, idx, &len);
            return enc_string(e, s, len);
        }
        case LUA_TTABLE:
            return enc_table(e, idx, depth);
        default: {
            snprintf(e->err, sizeof(e->err), "cannot encode %s as JSON", lua_typename(L, t));
            return false;
        }
    }
}

static int l_json_encode(lua_State *L) {
    if (lua_gettop(L) == 0) lua_pushnil(L);
    bool pretty = lua_toboolean(L, 2) != 0;

    char inline_buf[INLINE_ENCODE_CAP];
    JsonGuard *guard = push_guard(L);
    int keys_tbl_idx = 0;
    if (lua_type(L, 1) == LUA_TTABLE) {
        lua_newtable(L);
        keys_tbl_idx = lua_gettop(L);
    }

    Encoder e;
    e.L = L;
    e.guard = guard;
    buf_init(&e.buf, inline_buf, sizeof(inline_buf), &guard->buf);
    e.keys = NULL;
    e.keys_len = 0;
    e.keys_cap = 0;
    e.keys_tbl_idx = keys_tbl_idx;
    e.pretty = pretty;
    e.err[0] = '\0';

    if (!enc_value(&e, 1, 0)) {
        json_guard_free(guard);
        lua_pushstring(L, e.err);
        return lua_error(L);
    }

    lua_pushlstring(L, e.buf.data, e.buf.len);
    json_guard_free(guard);
    return 1;
}

// ---------- Decoder ----------

typedef struct {
    lua_State *L;
    JsonGuard *guard;
    const char *src;
    size_t len;
    size_t pos;
    bool keep_null;
    JsonBuf str_buf;
    char err[128];
} Decoder;

static bool dec_fail(Decoder *d, const char *msg) {
    snprintf(d->err, sizeof(d->err), "%s", msg);
    return false;
}

static void dec_ws(Decoder *d) {
    const char *s = d->src;
    size_t p = d->pos;
    size_t n = d->len;
    while (p < n) {
        char c = s[p];
        if (c == ' ' || c == '\t' || c == '\r' || c == '\n') {
            p++;
        } else {
            break;
        }
    }
    d->pos = p;
}

static int hex_val(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return 10 + (c - 'a');
    if (c >= 'A' && c <= 'F') return 10 + (c - 'A');
    return -1;
}

static bool parse_hex4(const char *p, uint32_t *out) {
    uint32_t v = 0;
    for (int i = 0; i < 4; i++) {
        int h = hex_val(p[i]);
        if (h < 0) return false;
        v = (v << 4) | (uint32_t)h;
    }
    *out = v;
    return true;
}

static bool buf_put_utf8(JsonBuf *b, uint32_t cp) {
    char utf8[4];
    size_t n;
    if (cp <= 0x7F) {
        utf8[0] = (char)cp;
        n = 1;
    } else if (cp <= 0x7FF) {
        utf8[0] = (char)(0xC0 | (cp >> 6));
        utf8[1] = (char)(0x80 | (cp & 0x3F));
        n = 2;
    } else if (cp <= 0xFFFF) {
        utf8[0] = (char)(0xE0 | (cp >> 12));
        utf8[1] = (char)(0x80 | ((cp >> 6) & 0x3F));
        utf8[2] = (char)(0x80 | (cp & 0x3F));
        n = 3;
    } else {
        utf8[0] = (char)(0xF0 | (cp >> 18));
        utf8[1] = (char)(0x80 | ((cp >> 12) & 0x3F));
        utf8[2] = (char)(0x80 | ((cp >> 6) & 0x3F));
        utf8[3] = (char)(0x80 | (cp & 0x3F));
        n = 4;
    }
    return buf_put(b, utf8, n);
}

static bool dec_string(Decoder *d) {
    const char *s = d->src;
    size_t n = d->len;
    size_t p = d->pos + 1; // skip opening '"'
    size_t chunk_start = p;
    bool used_buf = false;

    while (p < n) {
        unsigned char c = (unsigned char)s[p];
        if (c == '"') {
            if (!used_buf) {
                lua_pushlstring(d->L, s + chunk_start, p - chunk_start);
            } else {
                if (p > chunk_start && !buf_put(&d->str_buf, s + chunk_start, p - chunk_start)) {
                    return dec_fail(d, "out of memory while decoding JSON string");
                }
                lua_pushlstring(d->L, d->str_buf.data, d->str_buf.len);
            }
            d->pos = p + 1;
            return true;
        }
        if (c < 0x20) {
            return dec_fail(d, "unescaped control character in JSON string");
        }
        if (c == '\\') {
            if (!used_buf) {
                d->str_buf.len = 0;
                used_buf = true;
            }
            if (p > chunk_start && !buf_put(&d->str_buf, s + chunk_start, p - chunk_start)) {
                return dec_fail(d, "out of memory while decoding JSON string");
            }
            p++;
            if (p >= n) return dec_fail(d, "unterminated JSON string");
            char e = s[p++];
            switch (e) {
                case '"':  if (!buf_putc(&d->str_buf, '"'))  return dec_fail(d, "out of memory"); break;
                case '\\': if (!buf_putc(&d->str_buf, '\\')) return dec_fail(d, "out of memory"); break;
                case '/':  if (!buf_putc(&d->str_buf, '/'))  return dec_fail(d, "out of memory"); break;
                case 'b':  if (!buf_putc(&d->str_buf, '\b')) return dec_fail(d, "out of memory"); break;
                case 'f':  if (!buf_putc(&d->str_buf, '\f')) return dec_fail(d, "out of memory"); break;
                case 'n':  if (!buf_putc(&d->str_buf, '\n')) return dec_fail(d, "out of memory"); break;
                case 'r':  if (!buf_putc(&d->str_buf, '\r')) return dec_fail(d, "out of memory"); break;
                case 't':  if (!buf_putc(&d->str_buf, '\t')) return dec_fail(d, "out of memory"); break;
                case 'u': {
                    if (n - p < 4) return dec_fail(d, "invalid unicode escape");
                    uint32_t cp = 0;
                    if (!parse_hex4(s + p, &cp)) return dec_fail(d, "invalid unicode escape");
                    p += 4;
                    if (cp >= 0xD800 && cp <= 0xDBFF) {
                        if (n - p < 6 || s[p] != '\\' || s[p + 1] != 'u') {
                            return dec_fail(d, "unpaired high surrogate in unicode escape");
                        }
                        uint32_t lo = 0;
                        if (!parse_hex4(s + p + 2, &lo) || lo < 0xDC00 || lo > 0xDFFF) {
                            return dec_fail(d, "invalid low surrogate in unicode escape");
                        }
                        p += 6;
                        cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                    } else if (cp >= 0xDC00 && cp <= 0xDFFF) {
                        return dec_fail(d, "unpaired low surrogate in unicode escape");
                    }
                    if (!buf_put_utf8(&d->str_buf, cp)) return dec_fail(d, "out of memory");
                    break;
                }
                default: {
                    unsigned char ue = (unsigned char)e;
                    if (ue >= 0x20 && ue < 0x7f) {
                        snprintf(d->err, sizeof(d->err), "invalid escape \\%c", e);
                    } else {
                        snprintf(d->err, sizeof(d->err), "invalid escape \\x%02x", ue);
                    }
                    return false;
                }
            }
            chunk_start = p;
            continue;
        }
        p++;
    }
    return dec_fail(d, "unterminated JSON string");
}

static bool dec_number(Decoder *d) {
    const char *s = d->src;
    size_t n = d->len;
    size_t start = d->pos;
    size_t p = start;

    bool neg = false;
    if (p < n && s[p] == '-') {
        neg = true;
        p++;
    }
    if (p >= n) {
        snprintf(d->err, sizeof(d->err), "invalid JSON at byte %zu", start + 1);
        return false;
    }
    if (s[p] == '0') {
        p++;
    } else if (s[p] >= '1' && s[p] <= '9') {
        p++;
        while (p < n && s[p] >= '0' && s[p] <= '9') p++;
    } else {
        snprintf(d->err, sizeof(d->err), "invalid JSON at byte %zu", start + 1);
        return false;
    }

    bool is_float = false;
    if (p < n && s[p] == '.') {
        is_float = true;
        p++;
        if (p >= n || s[p] < '0' || s[p] > '9') {
            snprintf(d->err, sizeof(d->err), "invalid JSON at byte %zu", start + 1);
            return false;
        }
        while (p < n && s[p] >= '0' && s[p] <= '9') p++;
    }
    if (p < n && (s[p] == 'e' || s[p] == 'E')) {
        is_float = true;
        p++;
        if (p < n && (s[p] == '+' || s[p] == '-')) p++;
        if (p >= n || s[p] < '0' || s[p] > '9') {
            snprintf(d->err, sizeof(d->err), "invalid JSON at byte %zu", start + 1);
            return false;
        }
        while (p < n && s[p] >= '0' && s[p] <= '9') p++;
    }

    size_t num_len = p - start;

    // Fast path for integers up to 18 digits (cannot overflow int64_t).
    size_t digit_len = num_len - (neg ? 1 : 0);
    if (!is_float && digit_len <= 18) {
        int64_t val = 0;
        for (size_t i = start + (neg ? 1 : 0); i < p; i++) {
            val = val * 10 + (s[i] - '0');
        }
        if (neg) val = -val;
        lua_pushinteger(d->L, (lua_Integer)val);
        d->pos = p;
        return true;
    }

    // Copy to a NUL-terminated buffer so strtoll/strtod cannot scan past num_len.
    char stack_tmp[128];
    const char *num_cstr;
    if (num_len < sizeof(stack_tmp)) {
        memcpy(stack_tmp, s + start, num_len);
        stack_tmp[num_len] = '\0';
        num_cstr = stack_tmp;
    } else {
        d->str_buf.len = 0;
        if (!buf_put(&d->str_buf, s + start, num_len) || !buf_putc(&d->str_buf, '\0')) {
            return dec_fail(d, "out of memory while decoding JSON number");
        }
        num_cstr = d->str_buf.data;
    }

    if (!is_float) {
        errno = 0;
        char *endptr = NULL;
        long long iv = strtoll_l(num_cstr, &endptr, 10, NULL);
        if (errno == 0 && endptr == num_cstr + num_len) {
            lua_pushinteger(d->L, (lua_Integer)iv);
            d->pos = p;
            return true;
        }
    }

    errno = 0;
    char *endptr = NULL;
    double dv = strtod_l(num_cstr, &endptr, NULL);
    if (endptr != num_cstr + num_len || !isfinite(dv)) {
        return dec_fail(d, "JSON number out of range");
    }
    lua_pushnumber(d->L, (lua_Number)dv);
    d->pos = p;
    return true;
}

static bool dec_value(Decoder *d, int depth);

static bool dec_object(Decoder *d, int depth) {
    if (depth >= MAX_JSON_DEPTH) return dec_fail(d, "JSON nesting depth exceeded");
    if (!lua_checkstack(d->L, 6)) return dec_fail(d, "Lua stack overflow while decoding JSON");
    d->pos++; // skip '{'
    lua_newtable(d->L);
    dec_ws(d);
    if (d->pos < d->len && d->src[d->pos] == '}') {
        d->pos++;
        return true;
    }
    for (;;) {
        dec_ws(d);
        if (d->pos >= d->len || d->src[d->pos] != '"') {
            return dec_fail(d, "expected string key");
        }
        if (!dec_string(d)) return false;
        dec_ws(d);
        if (d->pos >= d->len || d->src[d->pos] != ':') {
            return dec_fail(d, "expected ':'");
        }
        d->pos++;
        if (!dec_value(d, depth + 1)) return false;
        lua_rawset(d->L, -3);
        dec_ws(d);
        if (d->pos < d->len && d->src[d->pos] == '}') {
            d->pos++;
            return true;
        }
        if (d->pos >= d->len || d->src[d->pos] != ',') {
            return dec_fail(d, "expected ',' or '}'");
        }
        d->pos++;
    }
}

static bool dec_array(Decoder *d, int depth) {
    if (depth >= MAX_JSON_DEPTH) return dec_fail(d, "JSON nesting depth exceeded");
    if (!lua_checkstack(d->L, 6)) return dec_fail(d, "Lua stack overflow while decoding JSON");
    d->pos++; // skip '['
    lua_newtable(d->L);
    dec_ws(d);
    if (d->pos < d->len && d->src[d->pos] == ']') {
        d->pos++;
        return true;
    }
    lua_Integer arr_idx = 0;
    for (;;) {
        if (!dec_value(d, depth + 1)) return false;
        lua_rawseti(d->L, -2, ++arr_idx);
        dec_ws(d);
        if (d->pos < d->len && d->src[d->pos] == ']') {
            d->pos++;
            return true;
        }
        if (d->pos >= d->len || d->src[d->pos] != ',') {
            return dec_fail(d, "expected ',' or ']'");
        }
        d->pos++;
    }
}

static bool dec_value(Decoder *d, int depth) {
    dec_ws(d);
    if (d->pos >= d->len) {
        snprintf(d->err, sizeof(d->err), "invalid JSON at byte %zu", d->pos + 1);
        return false;
    }
    char c = d->src[d->pos];
    switch (c) {
        case '"': return dec_string(d);
        case '{': return dec_object(d, depth);
        case '[': return dec_array(d, depth);
        case 't':
            if (d->len - d->pos >= 4 && memcmp(d->src + d->pos, "true", 4) == 0) {
                d->pos += 4;
                lua_pushboolean(d->L, 1);
                return true;
            }
            break;
        case 'f':
            if (d->len - d->pos >= 5 && memcmp(d->src + d->pos, "false", 5) == 0) {
                d->pos += 5;
                lua_pushboolean(d->L, 0);
                return true;
            }
            break;
        case 'n':
            if (d->len - d->pos >= 4 && memcmp(d->src + d->pos, "null", 4) == 0) {
                d->pos += 4;
                if (d->keep_null) {
                    lua_pushlightuserdata(d->L, (void *)&json_null_sentinel);
                } else {
                    lua_pushnil(d->L);
                }
                return true;
            }
            break;
        default:
            if (c == '-' || (c >= '0' && c <= '9')) {
                return dec_number(d);
            }
            break;
    }
    snprintf(d->err, sizeof(d->err), "invalid JSON at byte %zu", d->pos + 1);
    return false;
}

static int l_json_decode(lua_State *L) {
    if (lua_type(L, 1) != LUA_TSTRING) {
        lua_pushliteral(L, "expected JSON string");
        return lua_error(L);
    }
    size_t len = 0;
    const char *src = lua_tolstring(L, 1, &len);
    bool keep_null = lua_toboolean(L, 2) != 0;

    char inline_buf[INLINE_DECODE_CAP];
    JsonGuard *guard = push_guard(L);

    Decoder d;
    d.L = L;
    d.guard = guard;
    d.src = src;
    d.len = len;
    d.pos = 0;
    d.keep_null = keep_null;
    buf_init(&d.str_buf, inline_buf, sizeof(inline_buf), &guard->buf);
    d.err[0] = '\0';

    if (!dec_value(&d, 0)) {
        json_guard_free(guard);
        lua_pushstring(L, d.err);
        return lua_error(L);
    }
    dec_ws(&d);
    if (d.pos < d.len) {
        json_guard_free(guard);
        lua_pushfstring(L, "trailing JSON at byte %I", (lua_Integer)(d.pos + 1));
        return lua_error(L);
    }

    json_guard_free(guard);
    return 1;
}

void json_register(lua_State *L) {
    lua_createtable(L, 0, 1);
    lua_pushcfunction(L, json_guard_gc);
    lua_setfield(L, -2, "__gc");

    lua_pushvalue(L, -1);
    lua_pushcclosure(L, l_json_decode, 1);
    lua_setfield(L, -3, "json_decode");

    lua_pushvalue(L, -1);
    lua_pushcclosure(L, l_json_encode, 1);
    lua_setfield(L, -3, "json_encode");

    lua_pop(L, 1);

    lua_pushlightuserdata(L, (void *)&json_null_sentinel);
    lua_setfield(L, -2, "json_null");
}
