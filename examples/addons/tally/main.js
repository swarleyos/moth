const { clipboard, commands, notifications, settings, storage, tabs, ui } = moth;

/** Each one is { name, count }. */
let tallies = storage.get("tallies") ?? [];
let removing = false;

function save() {
  storage.set("tallies", tallies);
}

function add(name) {
  const clean = name.trim();
  if (!clean || tallies.some((tally) => tally.name === clean)) return;
  tallies.push({ name: clean, count: 0 });
  save();
}

const amount = (count) => `${count} ${settings.get("unit")}`.trim();
const total = () => tallies.reduce((sum, { count }) => sum + count, 0);

function sorted() {
  return settings.get("order") === "count" ? tallies.toSorted((a, b) => b.count - a.count) : tallies;
}

function copy() {
  clipboard.write(sorted().map(({ name, count }) => `${name}: ${amount(count)}`).join("\n"));
  notifications.show("Copied");
}

// MOTH calls render after everything the addon does, and shows what changed.
tabs.on("main", {
  render: () => [
    ui.input("New tally", "", "add"),
    ui.button("Add from clipboard", "paste"),
    ui.button("Copy as text", "copy"),
    ui.checkbox("Choose to remove", removing, "remove"),
    ui.list(
      "Tallies",
      sorted().map(({ name, count }) => ({ id: name, title: name, detail: amount(count) })),
      "choose",
    ),
    ...(tallies.length === 0 ? [ui.text("Nothing to count yet.", "muted")] : []),
    ...(settings.get("show_total") ? [ui.text(`Total: ${amount(total())}`)] : []),
  ],
  actions: {
    add,
    copy,
    paste: () => add(clipboard.read()),
    remove: (on) => (removing = on),
    choose(name) {
      if (removing) tallies = tallies.filter((tally) => tally.name !== name);
      else tallies.find((tally) => tally.name === name).count += settings.get("step");
      save();
    },
  },
});

commands.on("open", () => tabs.open("main"));
commands.on("copy", copy);
commands.on("count-all", () => {
  for (const tally of tallies) tally.count += settings.get("step");
  save();
  notifications.show(`Total: ${amount(total())}`);
});
