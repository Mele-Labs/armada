import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";
import { basename, join } from "node:path";
import { brotliCompressSync, constants as zlibConstants, gzipSync } from "node:zlib";

import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

import { answer, type Posted } from "./src/fixture/gateway";
import { pairing, STORE_AT } from "./src/fixture/store";
import { PARTS_JOB, scoreArtifact, toReviewTry } from "./src/fixture/artifacts";
import { blockSources } from "./src/fixture/blocks";
import {
  ARTIFACTS_JOB,
  artifactsJob,
  BLOCKS_JOB,
  blocksJob,
  everyState,
  fixtureMacs,
  markedJobs,
  markWaiting,
  mediaJob,
  partsJob,
  quizJob,
  type FixtureMac,
} from "./src/fixture/wire";
import { walksJob } from "./src/fixture/walks";

const read = (request: IncomingMessage): Promise<string> =>
  new Promise((resolve, reject) => {
    let body = "";
    request.setEncoding("utf8");
    request.on("data", (chunk: string) => (body += chunk));
    request.on("end", () => resolve(body));
    request.on("error", reject);
  });

/** A file from `src/fixture/media/`. iOS plays a video only from a server that answers a byte range. */
function sendMedia(
  request: IncomingMessage,
  response: ServerResponse,
  file: string,
  type: string | undefined,
) {
  const at = join(process.cwd(), "src/fixture/media", basename(file));
  if (!existsSync(at)) return response.writeHead(404).end();
  const bytes = readFileSync(at);
  const range = /^bytes=(\d*)-(\d*)$/.exec(request.headers.range ?? "");
  const headers = {
    "Content-Type": type ?? "application/octet-stream",
    "Accept-Ranges": "bytes",
  };
  if (range === null) return response.writeHead(200, headers).end(bytes);
  const from = Number(range[1] || 0);
  const to = Math.min(Number(range[2] || bytes.length - 1), bytes.length - 1);
  return response
    .writeHead(206, {
      ...headers,
      "Content-Range": `bytes ${from}-${to}/${bytes.length}`,
    })
    .end(bytes.subarray(from, to + 1));
}

/** Answers one Mac's routes from the fixture, holding `/api/live` open as the Gateway does. */
function serve(mac: () => FixtureMac, posted: Posted[]) {
  const streams = new Set<ServerResponse>();
  return async (request: IncomingMessage, response: ServerResponse, next?: () => void) => {
    const target = request.url ?? "/";
    const origin = request.headers.origin;
    if (origin !== undefined) {
      response.setHeader("Access-Control-Allow-Origin", origin);
      response.setHeader(
        "Access-Control-Allow-Headers",
        "content-type, x-pocket-device, x-pocket-time, x-pocket-signature, x-armada-device, x-armada-time, x-armada-nonce, x-armada-signature, x-armada-store",
      );
      response.setHeader("Access-Control-Allow-Methods", "GET, POST, OPTIONS");
    }
    const ours =
      target.startsWith("/api/") ||
      (target === "/pair" && request.method !== "GET") ||
      target.startsWith("/pair/") ||
      target.startsWith("/fixture-media/") ||
      target.startsWith(`${STORE_AT}/`);
    if (!ours) return next === undefined ? response.writeHead(404).end() : next();
    if (request.method === "OPTIONS") return response.writeHead(204).end();
    // A Mac that sleeps answers nothing, as one off the tailnet does.
    if (process.env["POCKET_FIXTURE_ASLEEP"] === mac().name) return request.socket.destroy();
    if (process.env["POCKET_FIXTURE_UNPAIRED"] === mac().name && target.startsWith("/api/")) {
      return response
        .writeHead(401, {
          "Content-Type": "text/plain",
        })
        .end("This phone is not paired with this Mac. Pair it again from Bridge, Settings, Phone.");
    }
    if (target.startsWith("/api/live")) {
      response.writeHead(200, {
        "Content-Type": "text/event-stream",
        "Cache-Control": "no-cache",
      });
      // A first beat at once, as the Gateway sends: the headers leave with it, and the phone reads its lists on connect.
      response.write(": beat\n\n");
      const beat = setInterval(() => response.write(": beat\n\n"), 15_000);
      streams.add(response);
      request.on("close", () => {
        clearInterval(beat);
        streams.delete(response);
      });
      return;
    }
    const body = await read(request);
    const said =
      pairing(
        mac(),
        request.method ?? "GET",
        target,
        body,
        `http://${request.headers.host}`,
        /^[0-9a-f]{128}$/.test(String(request.headers["x-armada-signature"] ?? "")),
      ) ??
      answer(
        mac(),
        posted,
        request.method ?? "GET",
        target,
        body,
        /^[0-9a-f]{128}$/.test(String(request.headers["x-pocket-signature"] ?? "")),
      );
    if (posted.length > 0)
      console.log(`[fixture ${mac().name}] ${JSON.stringify(posted.splice(0))}`);
    if (said.then !== undefined) {
      const { after, change } = said.then;
      setTimeout(
        () => streams.forEach((one) => one.write(`data: ${JSON.stringify(change)}\n\n`)),
        after,
      );
    }
    if (said.delay !== undefined) await new Promise((done) => setTimeout(done, said.delay));
    if (said.file !== undefined) return sendMedia(request, response, said.file, said.type);
    response
      .writeHead(
        said.status,
        said.type === undefined
          ? {}
          : {
              "Content-Type": said.type,
            },
      )
      .end(said.body);
  };
}

/**
 * `pnpm fixture`: the app on a fixture Gateway with two Macs. The Mac serving the app is `studio`; the
 * one on the next port, with CORS as the real Gateway answers it, is `laptop`. `src/fixture/seed.ts`
 * pairs the phone with both on first load. `POCKET_FIXTURE_UNPAIRED=laptop` makes that Mac answer 401, as a
 * Mac that forgot the phone does. `POCKET_FIXTURE_ASLEEP=laptop` makes it answer nothing.
 *
 * The store's path plays too: `/pair/store` on `studio`, a fixture store under `/fixture-store/v1/` (a code, two pending answers,
 * then signed in) and three Macs it lists: `studio`, already paired; `mini` on the port after `laptop`, which vouches; and `desk`
 * on the one after, which answers `not_vouched`. `src/fixture/store.ts`.
 */
function fixtureGateway(): Plugin {
  const now = Date.now();
  const macs = fixtureMacs(now, {
    studio: "studio",
    laptop: "laptop",
  });
  const states = everyState(now);
  macs["studio"]!.live.push(...states.live);
  Object.assign(macs["studio"]!.threads, states.threads);
  // The Job whose artifact and Ready to try card wait on him, first on the list.
  const parts = partsJob(now);
  macs["studio"]!.live.unshift(parts.listed);
  macs["studio"]!.needs.unshift(parts.listed);
  macs["studio"]!.threads[PARTS_JOB] = parts.thread;
  // The Job waiting on a round of a quiz, after the one that waits on the parts.
  const quizzed = quizJob(now);
  macs["studio"]!.live.splice(1, 0, quizzed.listed);
  macs["studio"]!.needs.splice(1, 0, quizzed.listed);
  macs["studio"]!.threads[quizzed.thread.session.id] = quizzed.thread;
  // The Job that showed a sketch, a document and a draft, one archived: the Artifacts screen's list.
  const showed = artifactsJob(now);
  macs["studio"]!.live.push(showed.listed);
  macs["studio"]!.needs.push(showed.listed);
  macs["studio"]!.threads[ARTIFACTS_JOB] = showed.thread;
  macs["studio"]!.shown[ARTIFACTS_JOB] = showed.shown;
  macs["studio"]!.artifacts = {
    // With a score vote beside them, which only its reader draws: `/jobs/studio/f2/artifact?id=sketch:Report shape`.
    [PARTS_JOB]: [
      ...parts.artifacts,
      scoreArtifact(now),
    ],
    [ARTIFACTS_JOB]: showed.artifacts,
  };
  // The Job that wrote documents as blocks, which the phone draws itself: `/jobs/studio/b4`.
  const wrote = blocksJob(now);
  macs["studio"]!.live.push(wrote.listed);
  macs["studio"]!.needs.push(wrote.listed);
  macs["studio"]!.threads[BLOCKS_JOB] = wrote.thread;
  macs["studio"]!.artifacts[BLOCKS_JOB] = wrote.artifacts;
  macs["studio"]!.blocks = blockSources();
  // A second Job ready to try, so To review shows its one Ready to try card with two Jobs in it.
  const second = toReviewTry(now);
  macs["studio"]!.threads["rv"]?.session.waiting_for?.unshift(second.item);
  macs["studio"]!.tries = {
    [PARTS_JOB]: parts.tries,
    rv: [
      second.card,
    ],
  };
  // Jobs marked for the list's Needs you and Ready for you groups.
  macs["studio"]!.live.unshift(...markedJobs(now));
  for (const mac of Object.values(macs)) markWaiting(mac.live);
  const media = mediaJob(now);
  macs["studio"]!.live.unshift(media.listed);
  macs["studio"]!.threads[media.listed.id] = media.thread;
  // The Job that showed walks in every state the thread's card draws.
  const walks = walksJob(now);
  macs["studio"]!.live.unshift(walks.listed);
  macs["studio"]!.threads[walks.listed.id] = walks.thread;
  // The two Macs only the store lists: no Jobs, so a paired one opens on an empty list.
  for (const name of [
    "mini",
    "desk",
  ])
    macs[name] = {
      name,
      needs: [],
      live: [],
      threads: {},
      kept: {},
      shown: {},
      repositories: [
        "armada",
      ],
      usage: macs["laptop"]!.usage,
      models: macs["laptop"]!.models,
    };
  macs["studio"]!.media = {
    [media.listed.id]: media.files,
    [walks.listed.id]: walks.files,
  };
  return {
    name: "pocket-fixture-gateway",
    configureServer(server) {
      server.middlewares.use(serve(() => macs["studio"]!, []));
      server.httpServer?.once("listening", () => {
        const { port, address } = server.httpServer!.address() as AddressInfo;
        [
          "laptop",
          "mini",
          "desk",
        ].forEach((name, at) => {
          const beside = createServer(serve(() => macs[name]!, []));
          beside.listen(port + 1 + at, address, () =>
            console.log(`  fixture ${name} Mac on port ${port + 1 + at}`),
          );
          server.httpServer!.once("close", () => beside.close());
        });
      });
    },
  };
}

/** Writes `<file>.br` and `<file>.gz` beside every built asset over 1 KB, for a host that serves them. */
function precompress(): Plugin {
  let out = "";
  return {
    name: "pocket-precompress",
    apply: "build",
    configResolved: (config) => void (out = join(config.root, config.build.outDir, "assets")),
    closeBundle() {
      for (const name of readdirSync(out)) {
        const file = join(out, name);
        if (/\.(br|gz)$/.test(name) || statSync(file).size <= 1024) continue;
        const bytes = readFileSync(file);
        writeFileSync(
          `${file}.br`,
          brotliCompressSync(bytes, {
            params: {
              [zlibConstants.BROTLI_PARAM_QUALITY]: 11,
            },
          }),
        );
        writeFileSync(
          `${file}.gz`,
          gzipSync(bytes, {
            level: 9,
          }),
        );
      }
    },
  };
}

// `appType: "spa"` so `/jobs/<Mac>/<id>` opens directly rather than 404ing.
export default defineConfig(({ mode }) => ({
  plugins: [
    react(),
    tailwindcss(),
    precompress(),
    ...(mode === "fixture"
      ? [
          fixtureGateway(),
        ]
      : []),
  ],
  appType: "spa",
}));
