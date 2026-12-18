// Short "The cabinet behind a big solar system": the distribution cabinet of the example
// "Transformer-rated metering with PV" in 3D, with the wires routed in it.
import { openExample } from "./walk.mjs";

// The workspace menu stands behind the name of the page.
const WORKSPACE_AT = [430, 12];

export const start = "window";
export const before = ["window"];
export const views = { window: async () => {} };
export const PARTS = {
    cabinet: { view: "window", from: [390, 214, 400, 450], to: [20, 420, 1040, 1170] },
};
export const FOOTER = [1760, "openecraft.org"];
export const CAPTIONS = {
    hook: ["Behind a big", "solar system"],
    what: ["Metering and grid", "protection: 88 kWp"],
    wires: ["Every wire routed in 3D,", "with its length."],
    end: ["Free. Open source.", "Runs in your browser."],
};

// The cabinet in 3D, without the Messages pane.
export async function prepare(api) {
    const { click, move, sleep } = api;
    await openExample(api, 13, 6000);
    await click(...WORKSPACE_AT, 250);
    await sleep(700);
    await click(WORKSPACE_AT[0] - 16, 65, 250);
    await sleep(3500);
    // The Messages pane makes room for the view.
    await click(1000, 598, 250);
    await sleep(500);
    await click(1032, 546, 250);
    await sleep(800);
    await click(858, 75, 250);
    await sleep(600);
    await click(862, 137, 250);
    await sleep(9000);
    await move(800, 600, 400);
    await sleep(600);
}

// A check run writes a picture of the window after each step.
const look = ({ mode, shot }, name) => mode === "check" ? shot("short-solar-" + name) : null;

export async function play(api) {
    const { say, pull, glide, wheel, zoomAt, sleep } = api;
    await say("hook", async () => { await pull(800, 620, 830, 616, 1400); });
    await look(api, "hook");
    await say("what", async () => { await pull(780, 620, 850, 606, 2800); });
    await look(api, "what");
    await say("wires", async () => {
        await zoomAt(590, 400, 9);
        await look(api, "near");
        await glide(560, 330, 700);
    });
    await look(api, "wires");
    await say("end", async () => { await pull(760, 620, 720, 620, 2200); });
}
