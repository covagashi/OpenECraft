// Short "Plan the room, not just the cabinet": the example "Pump room" in 3D: cabinets,
// pump and vessel, the pipes and motor cables routed through the room.
import { openExample } from "./walk.mjs";

// The workspace menu stands behind the name of the page.
const WORKSPACE_AT = [430, 12];
// A place on a pipe, in the view the camera starts with.
const PIPE = [638, 466];

export const start = "window";
export const before = ["window"];
export const views = { window: async () => {} };
export const PARTS = {
    room: { view: "window", from: [408, 245, 440, 420], to: [20, 410, 1040, 993] },
    data: { view: "window", from: [1018, 196, 262, 92], to: [140, 1440, 800, 281] },
};
export const FOOTER = [1800, "openecraft.org"];
export const CAPTIONS = {
    hook: ["Plan the room,", "not just the cabinet."],
    cabinets: ["Cabinets, pump, vessel:", "all in their place."],
    pipes: ["A pipe, routed in 3D,", "with its length."],
    end: ["Free. Open source.", "Runs in your browser."],
};

// The room in 3D, without the Messages pane.
export async function prepare(api) {
    const { click, move, drag, zoomAt, sleep } = api;
    await openExample(api, 10, 6000);
    await click(...WORKSPACE_AT, 250);
    await sleep(700);
    await click(WORKSPACE_AT[0] - 16, 65, 250);
    await sleep(3500);
    // The Messages pane makes room for the view.
    await click(1000, 598, 250);
    await sleep(500);
    await click(1032, 546, 250);
    await sleep(800);
    await click(100, 262, 250);
    await sleep(1500);
    await click(858, 75, 250);
    await sleep(600);
    await click(862, 137, 250);
    await sleep(9000);
    await drag(400, 600, 480, 640);
    await zoomAt(580, 420, 6);
    await move(440, 630, 400);
    await sleep(600);
}

// A check run writes a picture of the window after each step.
const look = ({ mode, shot }, name) => mode === "check" ? shot("short-pump-room-" + name) : null;

export async function play(api) {
    const { say, pull, tap, glide, sleep } = api;
    await say("hook", async () => { await pull(440, 630, 425, 630, 1500); });
    await look(api, "hook");
    await say("cabinets", async () => { await pull(425, 630, 440, 630, 2600); });
    await look(api, "cabinets");
    await say("pipes", async () => {
        await sleep(500);
        await tap(...PIPE, 600);
        await glide(PIPE[0] + 40, PIPE[1] + 60, 500);
    });
    await look(api, "pipes");
    await say("end", async () => { await pull(440, 630, 420, 632, 2400); });
}
