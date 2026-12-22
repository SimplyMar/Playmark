import fs from "node:fs";
const raw = process.argv[2]
  ? JSON.parse(fs.readFileSync(process.argv[2]))
  : await (
      await fetch("https://discord.com/api/v10/applications/detectable")
    ).json();
if (!Array.isArray(raw) || raw.length < 1000) throw Error("Invalid catalog");
const data = raw.map(
  ({
    name,
    id,
    icon_hash,
    cover_image_hash,
    aliases,
    themes,
    executables,
    third_party_skus,
  }) => ({
    name,
    id,
    icon_hash,
    cover_image_hash,
    aliases: aliases?.filter((a) => a !== name),
    themes: themes?.slice(0, 2),
    executables: executables?.filter(
      (e) => e.os === "win32" && !e.arguments && !e.is_launcher,
    ),
    third_party_skus: third_party_skus?.filter(
      (t) => t.distributor === "steam",
    ),
  }),
);
fs.writeFileSync("src-tauri/catalog.json", JSON.stringify(data));
