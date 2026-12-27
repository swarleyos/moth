<script lang="ts">
  import ViewList from "../components/ViewList.svelte";
  import { navigation } from "../navigation/navigation.svelte";
</script>

<h1>Home</h1>
<ViewList views={navigation.views.filter((view) => view.id !== "home")} />
