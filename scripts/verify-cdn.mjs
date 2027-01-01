import { readFileSync } from "node:fs";
import { setTimeout as wait } from "node:timers/promises";
import { assetName, releaseForTag, verifyCdn } from "./release.mjs";

const tag = process.argv[2];
const { channel, version } = releaseForTag(tag);
const read = (file) => readFileSync(new URL(`../release/${file}`, import.meta.url));
const files = { file: read(assetName), signature: read(`${assetName}.sig`), manifest: read("latest.json") };
const deadline = Date.now() + 360_000;

for (;;) {
  try {
    await verifyCdn(tag, files);
    console.log(`Verified ${channel} ${version} on the CDN`);
    break;
  } catch (error) {
    if (Date.now() >= deadline) throw error;
    console.log(`Waiting for CDN refresh: ${error.message}`);
    await wait(15_000);
  }
}
