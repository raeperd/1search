<script lang="ts">
  import { onMount } from "svelte";

  let input: HTMLInputElement;
  let query = $state("");
  let error = $state("");
  const focus = () => input?.focus();
  onMount(focus);
  function keydown(event: KeyboardEvent) {
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === "Escape") {
      event.preventDefault();
      void window.desktop.dismiss().catch(() => { error = "Could not dismiss the launcher."; });
    }
  }
</script>

<svelte:window onfocus={focus} onkeydown={keydown} />
<main>
  <header><span class="brand">1search</span><span class="hint">ctrl + alt + space</span></header>
  <label class="search">
    <span class="search-icon" aria-hidden="true">⌕</span>
    <input bind:this={input} bind:value={query} role="combobox" aria-label="Search" aria-expanded="false" aria-controls="results" autocomplete="off" spellcheck="false" placeholder="Search apps and the web…" />
  </label>
  <section id="results" aria-live="polite">
    <p>{error || (query ? "Search providers arrive in the next layer." : "Your next destination starts here.")}</p>
    <small>Try a bang such as !gh or !ㄴ</small>
  </section>
  <footer><span>Launcher foundation</span><kbd>esc to close</kbd></footer>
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
  input { width: 100%; border: 0; outline: 0; background: transparent; color: inherit; font: inherit; font-size: 23px; }
  input::placeholder { color: #767f91; }
  section { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; }
  section p { font-size: 14px; }
  footer { border-top: 1px solid #2b303b; padding-top: 16px; }
  kbd { font: inherit; }
</style>
