<script lang="ts">
  import '../app.css';
  let { children } = $props();
</script>

<div class="h-screen w-screen flex flex-col bg-zinc-900 text-zinc-100 select-none overflow-hidden">
  {@render children()}
</div>
