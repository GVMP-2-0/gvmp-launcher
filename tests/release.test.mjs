import assert from "node:assert/strict";
import { test } from "node:test";
import { createManifest, releaseForTag, uploadRelease } from "../scripts/release.mjs";

const expected = {
  channel: "beta",
  version: "0.1.1",
  url: "https://cdn.gvmp.de/s/live/launcher/beta/0.1.1/GVMP-Launcher.exe",
  manifest: "https://cdn.gvmp.de/s/live/launcher/beta/latest.json",
};

function fixture() {
  return {
    file: Buffer.from([0x4d, 0x5a, 0, 0x80, 0xff]),
    signature: Buffer.from("c2lnbmF0dXJl\r\n"),
    manifest: Buffer.from(JSON.stringify(createManifest("v0.1.1", "c2lnbmF0dXJl\r\n"))),
  };
}

test("the manifest uses the numeric version, the versioned CDN binary and the detached signature", () => {
  const manifest = createManifest("v12.34.56", "  c2lnbmF0dXJl\n");
  assert.equal(manifest.version, "12.34.56");
  assert.deepEqual(manifest.platforms, {
    "windows-x86_64": {
      signature: "c2lnbmF0dXJl",
      url: "https://cdn.gvmp.de/s/live/launcher/beta/12.34.56/GVMP-Launcher.exe",
    },
  });
  assert.equal(releaseForTag("v12.34.56").upload, "https://api.gvmp.de/launcher/release/beta/12.34.56");
  assert.throws(() => createManifest("v0.1.1", "  "));
  for (const tag of ["", "0.1.1", "v01.1.0", "v0.1", "v1.0.0/extra", "v0.1.1?key=value"]) {
    assert.throws(() => releaseForTag(tag));
  }
});

test("the beta endpoint receives exactly three multipart files with their original bytes", async () => {
  const files = fixture();
  const result = await uploadRelease("v0.1.1", files, "test-only", async (url, init) => {
    const request = new Request(url, init);
    assert.equal(request.url, "https://api.gvmp.de/launcher/release/beta/0.1.1");
    assert.equal(request.method, "POST");
    assert.equal(request.redirect, "error");
    assert.equal(request.headers.get("gvmp-key"), "test-only");
    assert.match(request.headers.get("content-type"), /^multipart\/form-data; boundary=/);
    const parts = await request.formData();
    assert.deepEqual([...parts.keys()], ["file", "signature", "manifest"]);
    for (const [field, name] of Object.entries({
      file: "GVMP-Launcher.exe", signature: "GVMP-Launcher.exe.sig", manifest: "latest.json",
    })) {
      const part = parts.get(field);
      assert.equal(part.name, name);
      assert.deepEqual(Buffer.from(await part.arrayBuffer()), files[field]);
    }
    return Response.json(expected);
  });
  assert.deepEqual(result, expected);
});

test("invalid inputs never start an upload", async () => {
  let requests = 0;
  const send = async () => { requests++; return Response.json(expected); };
  await assert.rejects(uploadRelease("v0.1.1", fixture(), "", send), /GVMP_API_KEY/);
  await assert.rejects(uploadRelease("v0.1.2", fixture(), "test-only", send), /do not match/);
  for (const override of [
    { file: Buffer.alloc(0) },
    { signature: Buffer.from("other") },
    { manifest: Buffer.from(fixture().manifest.toString().replace("/live/", "/")) },
    { manifest: Buffer.from(fixture().manifest.toString().replace("/beta/", "/stable/")) },
  ]) {
    await assert.rejects(uploadRelease("v0.1.1", { ...fixture(), ...override }, "test-only", send), /do not match/);
  }
  assert.equal(requests, 0);
});

test("the uploader fails on HTTP errors or an inconsistent response without logging response data", async () => {
  for (const status of [301, 401, 409, 500]) {
    const send = async () => new Response("sensitive response", { status });
    await assert.rejects(uploadRelease("v0.1.1", fixture(), "test-only", send), {
      message: `GVMP upload failed (HTTP ${status})`,
    });
  }
  for (const key of Object.keys(expected)) {
    const send = async () => Response.json({ ...expected, [key]: "different" });
    await assert.rejects(uploadRelease("v0.1.1", fixture(), "test-only", send), /Unexpected GVMP response/);
  }
  await assert.rejects(uploadRelease("v0.1.1", fixture(), "test-only", async () => new Response("invalid")), /Unexpected GVMP response/);
});
