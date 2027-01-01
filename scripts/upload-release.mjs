import { readFileSync } from "node:fs";
import { assetName, needsUpload, uploadRelease } from "./release.mjs";

const tag = process.argv[2];
const read = (file) => readFileSync(new URL(`../release/${file}`, import.meta.url));

try {
  const files = {
    file: read(assetName),
    signature: read(`${assetName}.sig`),
    manifest: read("latest.json"),
  };
  if (await needsUpload(tag, files)) {
    const result = await uploadRelease(tag, files, process.env.GVMP_API_KEY);
    console.log(`Released ${result.channel} ${result.version}\n${result.url}\n${result.manifest}`);
  } else {
    console.log(`CDN already has the verified files for ${tag}`);
  }
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
