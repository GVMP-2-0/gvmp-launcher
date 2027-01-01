import { readFileSync, writeFileSync } from "node:fs";
import { releaseForTag } from "./release.mjs";

const root = new URL("../", import.meta.url);
const read = (file) => readFileSync(new URL(file, root), "utf8");

function replaceOnce(text, pattern, replacement) {
  if (text.match(pattern)?.length !== 1) throw new Error(`Expected one match for ${pattern}`);
  return text.replace(pattern, replacement);
}

function prepare(version) {
  const { channel, manifest, downloadTemplate } = releaseForTag(`v${version}`);
  const pkg = JSON.parse(read("package.json"));
  const lock = JSON.parse(read("package-lock.json"));
  const tauri = JSON.parse(read("src-tauri/tauri.conf.json"));
  const launcher = read("launcher.config.json");
  const download = JSON.parse(launcher).links.download;
  const cargo = replaceOnce(read("Cargo.toml"), /(\[workspace\.package\]\s*version = )"[^"]+"/g, `$1"${version}"`);
  let crates = read("Cargo.lock");
  for (const name of ["gvmp-launcher", "gvmp-launcher-core"]) {
    crates = replaceOnce(crates, new RegExp(`(name = "${name}"\\s+version = )"[^"]+"`, "g"), `$1"${version}"`);
  }

  pkg.version = lock.version = lock.packages[""].version = version;
  tauri.plugins.updater.endpoints = [manifest];
  const json = (value) => `${JSON.stringify(value, null, 2)}\n`;
  const files = {
    "package.json": json(pkg),
    "package-lock.json": json(lock),
    "Cargo.toml": cargo,
    "Cargo.lock": crates,
    "src-tauri/tauri.conf.json": json(tauri),
    "launcher.config.json": launcher.replace(JSON.stringify(download), JSON.stringify(downloadTemplate)),
  };
  if (JSON.parse(files["launcher.config.json"]).links.download !== downloadTemplate) {
    throw new Error("Cannot locate the launcher download template");
  }
  for (const [file, contents] of Object.entries(files)) {
    if (read(file) !== contents) writeFileSync(new URL(file, root), contents);
  }
  console.log(`Prepared ${version} (${channel}). Review the diff before staging.`);
}

try {
  if (process.argv.length !== 3) throw new Error("Usage: npm run prepare-release -- X.Y.Z[-beta.N]");
  prepare(process.argv[2]);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
