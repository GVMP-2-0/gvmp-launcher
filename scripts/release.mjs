import { isDeepStrictEqual } from "node:util";

export const assetName = "GVMP-Launcher.exe";
export const platform = "windows-x86_64";

const tagPattern = /^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-beta\.([1-9]\d*))?$/;

export function releaseForTag(tag) {
  const match = typeof tag === "string" && tag.match(tagPattern);
  if (!match || match.slice(1).some((n) => n && (n.length > 20 || BigInt(n) > 18446744073709551615n))) {
    throw new Error("Expected vX.Y.Z or vX.Y.Z-beta.N with N >= 1");
  }
  const version = tag.slice(1);
  const channel = match[4] ? "beta" : "stable";
  const cdn = `https://cdn.gvmp.de/s/live/launcher/${channel}`;
  const downloadTemplate = `${cdn}/{version}/${assetName}`;
  return {
    version,
    channel,
    manifest: `${cdn}/latest.json`,
    downloadTemplate,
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

function verifyManifest(manifest, files, release) {
  const target = manifest.platforms?.[platform];
  const signature = files.signature.toString("utf8").trim();
  if (!files.file.length || !signature || manifest.version !== release.version ||
      target?.url !== release.url || target.signature !== signature) {
    throw new Error("Release files do not match the tag, CDN URL or signature");
  }
}

function getCdnFile(send, url, accept) {
  return send(url, {
    headers: { "User-Agent": "GVMP-Launcher/1.0", Accept: accept },
    redirect: "error",
    signal: AbortSignal.timeout(45_000),
  });
}

async function verifyRemoteFiles(release, manifest, files, send) {
  verifyManifest(manifest, files, release);
  if (!isDeepStrictEqual(manifest, JSON.parse(files.manifest.toString("utf8")))) {
    throw new Error("CDN manifest does not match the verified manifest");
  }
  const exe = await getCdnFile(send, release.url, "application/octet-stream");
  if (exe.status !== 200 || !files.file.equals(Buffer.from(await exe.arrayBuffer()))) {
    throw new Error("CDN executable does not match the verified Windows build");
  }
}

export async function needsUpload(tag, files, send = fetch) {
  const release = releaseForTag(tag);
  const response = await getCdnFile(send, `${release.manifest}?check=${Date.now()}`, "application/json");
  if (response.status === 404) return true;
  if (response.status !== 200) throw new Error(`Cannot check existing release (HTTP ${response.status})`);
  const manifest = await response.json();
  const live = manifest.version;
  if (typeof live !== "string") throw new Error("Missing version in live manifest");
  if (live === release.version) {
    await verifyRemoteFiles(release, manifest, files, send);
    return false;
  }
  const current = releaseForTag(`v${live}`);
  if (current.channel !== release.channel && !(release.channel === "beta" && /^0\.1\.[1-7]$/.test(live))) {
    throw new Error("Unexpected channel in live manifest");
  }
  const parts = (version) => version.split(/-beta\.|\./).map(BigInt);
  const previous = parts(live);
  const next = parts(release.version);
  for (let i = 0; i < next.length; i++) {
    if (next[i] > previous[i]) return true;
    if (next[i] < previous[i]) break;
  }
  throw new Error(`CDN already has ${live}. Refusing to overwrite or downgrade.`);
}

export async function verifyCdn(tag, files, send = fetch) {
  const release = releaseForTag(tag);
  const manifest = await getCdnFile(send, release.manifest, "application/json");
  if (manifest.status !== 200) throw new Error(`Manifest unavailable (HTTP ${manifest.status})`);
  await verifyRemoteFiles(release, await manifest.json(), files, send);
}

export async function uploadRelease(tag, files, apiKey, send = fetch) {
  if (!apiKey?.trim() || /[\r\n]/.test(apiKey)) throw new Error("Missing or invalid GVMP_API_KEY");
  const release = releaseForTag(tag);
  const { version, upload, url, channel, manifest: manifestUrl } = release;
  verifyManifest(JSON.parse(files.manifest.toString("utf8")), files, release);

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
