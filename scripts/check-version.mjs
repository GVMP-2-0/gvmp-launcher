import { appendFileSync, readFileSync } from "node:fs";
import { releaseForTag } from "./release.mjs";

const root = new URL("..", import.meta.url);
const readJson = (file) => JSON.parse(readFileSync(new URL(file, root), "utf8"));
const packageVersion = readJson("package.json").version;
const lock = readJson("package-lock.json");
const tauri = readJson("src-tauri/tauri.conf.json");
const cargoManifest = readFileSync(new URL("Cargo.toml", root), "utf8");
const cargoLock = readFileSync(new URL("Cargo.lock", root), "utf8").replaceAll("\r\n", "\n");
const crates = new Map(
  [...cargoLock.matchAll(/^name = "([^"]+)"\nversion = "([^"]+)"/gm)].map(([, name, version]) => [name, version]),
);
const cargoVersion = /\[workspace\.package\][^[]*?\nversion\s*=\s*"([^"]+)"/.exec(cargoManifest)?.[1];
const tag = process.argv[2] ?? `v${packageVersion}`;
const { version, channel, manifest, downloadTemplate } = releaseForTag(tag);

const problems = [];
for (const name of ["gvmp-launcher", "gvmp-launcher-core"]) {
  if (crates.get(name) !== packageVersion) problems.push(`Cargo.lock has a different version for ${name}`);
}
const tauriApi = lock.packages?.["node_modules/@tauri-apps/api"]?.version;
const minor = (version) => version?.split(".").slice(0, 2).join(".");
if (!tauriApi || minor(crates.get("tauri")) !== minor(tauriApi)) {
  problems.push(`Rust tauri ${crates.get("tauri")} and @tauri-apps/api ${tauriApi} must share the same major and minor version`);
}
if (cargoVersion !== packageVersion) {
  problems.push(`Cargo.toml has ${cargoVersion}, package.json has ${packageVersion}`);
}
if (lock.version !== packageVersion || lock.packages?.[""]?.version !== packageVersion) {
  problems.push(`package-lock.json does not match package.json version ${packageVersion}`);
}
if (tauri.version !== "../package.json") {
  problems.push("Tauri must use the version from package.json");
}
if (version !== packageVersion) {
  problems.push(`tag ${tag} does not match version ${packageVersion}`);
}
const updater = tauri.plugins?.updater;
if (updater?.requireSignedVersion !== true || !updater.pubkey?.trim()) {
  problems.push("Tauri must require versioned signatures and include the updater public key");
}
if (updater?.endpoints?.length !== 1 || updater.endpoints[0] !== manifest) {
  problems.push("Tauri update endpoint does not match the GVMP manifest URL");
}
if (readJson("launcher.config.json").links?.download !== downloadTemplate) {
  problems.push("Manual download URL does not match the GVMP release URL");
}
if (problems.length > 0) {
  console.error(problems.join("\n"));
  process.exit(1);
}
if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `channel=${channel}\n`);
console.log(`version ${packageVersion} (${channel})`);
