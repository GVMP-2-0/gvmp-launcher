export const channel = "beta";
export const assetName = "GVMP-Launcher.exe";
export const platform = "windows-x86_64";
const cdn = `https://cdn.gvmp.de/s/live/launcher/${channel}`;
export const manifestUrl = `${cdn}/latest.json`;
export const downloadTemplate = `${cdn}/{version}/${assetName}`;

export function releaseForTag(tag) {
  if (!/^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(tag)) {
    throw new Error("Expected a release tag in the form vX.Y.Z");
  }
  const version = tag.slice(1);
  return {
    version,
    upload: `https://api.gvmp.de/launcher/release/${channel}/${version}`,
    url: downloadTemplate.replace("{version}", version),
  };
}

export function createManifest(tag, signature) {
  const { version, url } = releaseForTag(tag);
  if (!signature.trim()) throw new Error("Missing update signature");
  return {
    version,
    pub_date: new Date().toISOString(),
    platforms: { [platform]: { signature: signature.trim(), url } },
  };
}

export async function uploadRelease(tag, files, apiKey, send = fetch) {
  if (!apiKey?.trim() || /[\r\n]/.test(apiKey)) throw new Error("Missing or invalid GVMP_API_KEY");
  const { version, upload, url } = releaseForTag(tag);
  const manifest = JSON.parse(files.manifest.toString("utf8"));
  const target = manifest.platforms?.[platform];
  const signature = files.signature.toString("utf8").trim();
  if (!files.file.length || !signature || manifest.version !== version ||
      target?.url !== url || target.signature !== signature) {
    throw new Error("Release files do not match the tag, CDN URL or signature");
  }

  const body = new FormData();
  body.set("file", new Blob([files.file], { type: "application/octet-stream" }), assetName);
  body.set("signature", new Blob([files.signature], { type: "application/octet-stream" }), `${assetName}.sig`);
  body.set("manifest", new Blob([files.manifest], { type: "application/json" }), "latest.json");
  const response = await send(upload, {
    method: "POST",
    headers: { "gvmp-key": apiKey },
    body,
    redirect: "error",
    signal: AbortSignal.timeout(120_000),
  });
  if (response.status !== 200) throw new Error(`GVMP upload failed (HTTP ${response.status})`);
  const result = await response.json().catch(() => null);
  if (result?.channel !== channel || result.version !== version ||
      result.url !== url || result.manifest !== manifestUrl) {
    throw new Error("Unexpected GVMP response. Check the CDN before attempting another upload.");
  }
  return { channel, version, url, manifest: manifestUrl };
}
