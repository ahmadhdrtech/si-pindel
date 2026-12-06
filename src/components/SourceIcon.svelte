<script lang="ts">
  let { source, size = 18 }: { source: string; size?: number } = $props();
  const glyph: Record<string, string> = {
    youtube: "▶",
    instagram: "◎",
    tiktok: "♪",
    telegram: "➤",
    whatsapp: "✆",
    web: "🌐",
    manual: "✎",
  };
  const color: Record<string, string> = {
    youtube: "#d33a2c",
    instagram: "#c13584",
    tiktok: "#111",
    telegram: "#2a9ad6",
    whatsapp: "#25a35a",
    web: "#4f6b60",
    manual: "#b07a1e",
  };
</script>

<span
  class="src"
  style:width="{size}px"
  style:height="{size}px"
  style:font-size="{size * 0.6}px"
  style:background={color[source] ?? color.web}
  title={source}>{glyph[source] ?? glyph.web}</span
>

<style>
  .src {
    display: inline-grid;
    place-items: center;
    border-radius: 6px;
    color: #fff;
    flex: none;
    line-height: 1;
  }
</style>
