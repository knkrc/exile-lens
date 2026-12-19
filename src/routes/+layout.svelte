<script lang="ts">
  import "../app.css";
  import { installDevMock } from "$lib/devmock";
  installDevMock();
  let { children } = $props();
</script>

{@render children()}
