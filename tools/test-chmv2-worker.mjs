// PlanetX Lite · Apache-2.0. node tools/test-chmv2-worker.mjs [https://...workers.dev]
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {inflateSync} from "node:zlib";
import worker from "./chmv2-worker.mjs";

const endpoint = process.argv[2];
const origin = "https://valery35.github.io";
const name = "/1210323120.tif";
async function request(path, range, method = "GET") {
  const headers = {Origin: origin};
  if (range) headers.Range = "bytes=" + range;
  const req = new Request(new URL(path, endpoint || "https://example.invalid"), {method, headers});
  const response = await (endpoint ? fetch(req) : worker.fetch(req));
  assert.equal(response.headers.get("access-control-allow-origin"), origin);
  return response;
}
for (const [path, range, method, status] of [
  ["/other.tif", "0-10", "GET", 404], [name + "?url=x", "0-10", "GET", 404],
  [name, "", "OPTIONS", 204], [name, "", "POST", 405], [name, "", "GET", 416],
  [name, "2-1", "GET", 416], [name, "0-1048576", "GET", 416]
]) assert.equal((await request(path, range, method)).status, status, path + " " + range);

// XYZ 16/43802/20129, tile (26,33) in the original COG. GDAL ReadRaster, 512 x 512 UInt8.
for (const [start, length] of [[0,131072], [134994547,34770]]) {
  const range = start + "-" + (start + length - 1);
  const r = await request(name, range);
  assert.equal(r.status, 206);
  assert.ok(r.headers.get("content-range")?.startsWith("bytes " + range + "/"));
  const bytes = Buffer.from(await r.arrayBuffer());
  assert.equal(bytes.length, length);
  if (!start) assert.equal(bytes.readUInt32LE(0), 0x002a4949);
  else {
    const heights = inflateSync(bytes);
    assert.equal(heights.length, 512 * 512);
    assert.equal(createHash("sha256").update(heights).digest("hex"),
      "db843ae947f27649e8bcaf328a42c605ae971345041e7315b3475aa745babbf4");
  }
}
console.log("CHMv2 OK", endpoint || "local worker", "262144 pixels match GDAL");
