import { readFileSync, writeFileSync } from "node:fs";
import { createManifest, platform } from "./release.mjs";

const [tag, signatureFile, outputFile] = process.argv.slice(2);

if (!tag || !signatureFile || !outputFile || process.argv.length !== 5) {
  console.error("usage: update-manifest.mjs <tag> <signature file> <output file>");
  process.exit(1);
}

const manifest = createManifest(tag, readFileSync(signatureFile, "utf8"));
writeFileSync(outputFile, `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`${outputFile}: ${manifest.version} -> ${manifest.platforms[platform].url}`);
