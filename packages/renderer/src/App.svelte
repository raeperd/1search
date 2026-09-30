<script lang="ts">
  import { onMount } from "svelte";
  import type { Reply } from "../../core/protocol";

  let input: HTMLInputElement;
  let query = $state("");
  let reply = $state<Reply>({ requestId: 0, results: [], warnings: [] });
  let selected = $state(0);
  let error = $state("");
  let pending = $state(false);
  let composing = $state(false);
  let executing = $state(false);
  let requestId = 0;
  const focus = () => input?.focus();
  onMount(focus);
  $effect(() => {
    if (reply.results[selected])
      document.getElementById(`result-${selected}`)?.scrollIntoView({ block: "nearest" });
  });
  $effect(() => {
    const text = query;
    const id = ++requestId;
    selected = 0;
    reply = { requestId: id, results: [], warnings: [] };
    error = "";
    pending = !!text.trim();
    let current = true;
    void window.desktop.query({ requestId: id, text }).then(
      (value) => { if (current) { reply = value; pending = false; } },
      () => { if (current) { error = "Search failed. Try again."; pending = false; } },
    );
    return () => { current = false; };
  });
  async function execute(index: number) {
    const result = reply.results[index];
    if (!result || executing || pending || composing) return;
    executing = true;
    try {
      await window.desktop.execute({ requestId: reply.requestId, id: result.id });
      query = "";
    } catch { error = "Could not open that result. Search again."; }
    finally { executing = false; }
  }
  function keydown(event: KeyboardEvent) {
    if (event.isComposing || event.keyCode === 229 || composing) return;
    if (event.key === "Escape") {
      event.preventDefault();
      query = "";
      void window.desktop.dismiss().catch(() => { error = "Could not dismiss the launcher."; });
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const count = reply.results.length;
      if (count) selected = (selected + (event.key === "ArrowDown" ? 1 : count - 1)) % count;
    } else if (event.key === "Enter") {
      event.preventDefault();
      void execute(selected);
    }
  }
</script>

<svelte:window onfocus={focus} onkeydown={keydown} />
<main>
  <header><span class="brand">1search</span><span class="hint">web · extensions</span></header>
  <label class="search">
    <span class="search-icon" aria-hidden="true">⌕</span>
    <input bind:this={input} bind:value={query} role="combobox" aria-label="Search" aria-controls="results" aria-expanded={reply.results.length > 0} aria-activedescendant={reply.results[selected] ? `result-${selected}` : undefined} oncompositionstart={() => { composing = true; }} oncompositionend={() => { composing = false; }} autocomplete="off" spellcheck="false" maxlength="4096" placeholder="Search the web and your extensions…" />
  </label>
  <div class="content">
    <div id="results" role="listbox" aria-label="Search results">
      {#each reply.results as result, index (result.id)}
        <button id={`result-${index}`} role="option" aria-selected={selected === index} class:active={selected === index} tabindex="-1" onclick={() => execute(index)}>
          <span class="result-title">{result.title}</span><span class="subtitle">{result.subtitle}</span>
        </button>
      {/each}
    </div>
    {#if !reply.results.length}
      <section><p>{pending ? "Searching…" : query ? "No results" : "Your next destination starts here."}</p><small>Try !gh swift or !ㄴ 서울 날씨</small></section>
    {/if}
    <p class="notice" role="status">{error || reply.warnings.join(" · ")}</p>
  </div>
  <footer><span>{reply.results.length ? `${reply.results.length} results` : "Local extensions, one search"}</span><kbd>↑↓ select · enter open · esc close</kbd></footer>
</main>

<style>
  :global(*) { box-sizing: border-box; }
  :global(body) { margin: 0; background: #17191f; color: #edf0f6; font-family: -apple-system, BlinkMacSystemFont, sans-serif; }
  main { height: 100vh; padding: 24px; display: flex; flex-direction: column; }
  header, footer { display: flex; align-items: center; justify-content: space-between; }
  header { margin-bottom: 20px; }
  .brand { font-weight: 650; letter-spacing: -.4px; }
  .hint, small, footer { color: #9298a8; font-size: 12px; }
  .search { display: flex; align-items: center; gap: 12px; border-bottom: 1px solid #3a4050; padding-bottom: 15px; }
  .search-icon { color: #9eb9ff; font-size: 30px; }
  input { width: 100%; border: 0; outline: 0; background: transparent; color: inherit; font: inherit; font-size: 21px; }
  input::placeholder { color: #767f91; }
  .content { flex: 1; min-height: 0; overflow: auto; padding-top: 10px; }
  button { display: flex; flex-direction: column; gap: 5px; text-align: left; width: 100%; padding: 12px; background: transparent; border: 0; border-radius: 7px; color: inherit; cursor: pointer; }
  button.active { background: #2b3345; }
  .result-title { font-size: 14px; }
  .subtitle { font-size: 12px; color: #a0abbd; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 100%; }
  section { min-height: 130px; display: flex; flex-direction: column; align-items: center; justify-content: center; }
  section p { font-size: 14px; }
  .notice { font-size: 12px; color: #e9b783; }
  footer { border-top: 1px solid #2b303b; padding-top: 16px; }
  kbd { font: inherit; }
</style>
