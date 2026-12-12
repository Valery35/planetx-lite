// PlanetX Lite · Apache-2.0. Separate service for web builds only.
// Set PLANETX_CHMV2_ROOT to the HTTPS origin of this worker at build time.
const base = "https://dataforgood-fb-data.s3.amazonaws.com/forests/v2/global/dinov3_global_chm_v2_ml3/chm/";
const headers = {
  "Access-Control-Allow-Origin": "https://valery35.github.io",
  "Access-Control-Allow-Methods": "GET, OPTIONS",
  "Access-Control-Allow-Headers": "Range",
  "Access-Control-Expose-Headers": "Content-Range",
};
export default {
  async fetch(request) {
    const {pathname, search} = new URL(request.url);
    const error = status => new Response(null, {status, headers});
    if (search || !/^\/[0-3]{10}\.tif$/.test(pathname)) return error(404);
    if (request.method === "OPTIONS") return error(204);
    if (request.method !== "GET") return error(405);
    const range = request.headers.get("Range") || "";
    const match = /^bytes=(\d{1,10})-(\d{1,10})$/.exec(range);
    if (!match) return error(416);
    const start = Number(match[1]), end = Number(match[2]);
    if (end < start || end - start >= 1048576) return error(416);
    let data;
    try {
      data = await fetch(base + pathname.slice(1), {
        headers: {Range: range}, redirect: "manual"
      });
    } catch {
      return error(502);
    }
    const got = data.headers.get("Content-Range") || "";
    if (data.status !== 206 || !got.startsWith(`bytes ${start}-${end}/`)) {
      await data.body?.cancel();
      return error(data.status === 404 ? 404 : 502);
    }
    return new Response(data.body, {status: 206, headers: {
      ...headers, "Content-Range": got, "Content-Type": "application/octet-stream"
    }});
  }
};
