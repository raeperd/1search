// Standalone Lua 5.4 interpreter bundled with luacast, adding three POSIX/macOS primitives
// (_sys.fs_list, _sys.fs_stat, _sys.sleep) that standard Lua lacks. Zero dependency on Rust.

#include <dirent.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/attr.h>
#include <time.h>
#include <unistd.h>

#include "lauxlib.h"
#include "lua.h"
#include "lualib.h"

static int sys_fs_list(lua_State *L) {
    const char *path = luaL_checkstring(L, 1);
    lua_newtable(L);
    DIR *dir = opendir(path);
    if (!dir) return 1;
    lua_Integer n = 0;
    for (struct dirent *ent; (ent = readdir(dir)) != NULL;) {
        if (strcmp(ent->d_name, ".") == 0 || strcmp(ent->d_name, "..") == 0) continue;
        lua_pushstring(L, ent->d_name);
        lua_rawseti(L, -2, ++n);
    }
    closedir(dir);
    return 1;
}

static int sys_fs_stat(lua_State *L) {
    const char *path = luaL_checkstring(L, 1);
    char real[PATH_MAX];
    if (!realpath(path, real)) return 0;
    struct attrlist attr;
    memset(&attr, 0, sizeof(attr));
    attr.bitmapcount = ATTR_BIT_MAP_COUNT;
    attr.commonattr = ATTR_CMN_MODTIME | ATTR_CMN_ADDEDTIME;
    struct __attribute__((packed, aligned(4))) {
        u_int32_t length;
        struct timespec modified;
        struct timespec added;
    } reply;
    memset(&reply, 0, sizeof(reply));
    if (getattrlist(path, &attr, &reply, sizeof(reply), 0) != 0 || reply.length != sizeof(reply)) {
        return 0;
    }
    lua_pushstring(L, real);
    lua_pushnumber(L, (double)reply.modified.tv_sec + (double)reply.modified.tv_nsec / 1e9);
    lua_pushnumber(L, (double)reply.added.tv_sec + (double)reply.added.tv_nsec / 1e9);
    return 3;
}

static int sys_sleep(lua_State *L) {
    lua_Number ms = luaL_checknumber(L, 1);
    if (ms > 0) {
        double secs = ms / 1000.0;
        time_t whole = (time_t)secs;
        long nsec = (long)((secs - (double)whole) * 1e9);
        if (nsec < 0) nsec = 0;
        if (nsec > 999999999L) nsec = 999999999L;
        struct timespec ts = { whole, nsec };
        nanosleep(&ts, NULL);
    }
    return 0;
}

int main(int argc, char **argv) {
    lua_State *L = luaL_newstate();
    if (!L) return 1;
    luaL_openlibs(L);

    luaL_Reg sys[] = {
        { "fs_list", sys_fs_list },
        { "fs_stat", sys_fs_stat },
        { "sleep", sys_sleep },
        { NULL, NULL },
    };
    luaL_newlib(L, sys);
    lua_setglobal(L, "_sys");

    int status = LUA_OK;
    if (argc >= 3 && strcmp(argv[1], "-e") == 0) {
        status = luaL_dostring(L, argv[2]);
    } else if (argc >= 2) {
        status = luaL_dofile(L, argv[1]);
    }
    if (status != LUA_OK) {
        const char *msg = lua_tostring(L, -1);
        fprintf(stderr, "%s\n", msg ? msg : "lua error");
        lua_close(L);
        return 1;
    }
    lua_close(L);
    return 0;
}
