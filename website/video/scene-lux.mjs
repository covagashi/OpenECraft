// Short "Is this office bright enough?": the example "Office lighting" in the Lighting
// workspace: the map of the illuminance, the row of the open-plan office in the results,
// and a luminaire dragged to another place, with the map following.
import { openExample, WORKSPACE } from "./walk.mjs";

const LIGHTING = [318, 214];
// The last luminaire of the first row of the office, and where it goes.
const [LAMP, TO] = [[663, 230], [618, 262]];

export const start = "window";
export const before = ["window"];
export const views = { window: async () => {} };
export const PARTS = {
    map: { view: "window", from: [420, 194, 285, 366], to: [40, 400, 720, 925] },
    legend: { view: "window", from: [906, 338, 86, 236], to: [790, 560, 250, 686] },
    result: { view: "window", from: [780, 612, 212, 46], to: [190, 1365, 700, 152] },
};
export const FOOTER = [1640, "openecraft.org"];
export const CAPTIONS = {
    hook: ["Is this office", "bright enough?"],
    map: ["The light on the plan,", "calculated."],
    result: ["Required: 500 lx.", "Reached: 613 lx."],
    move: ["Move a lamp.", "The map follows."],
    end: ["Free. Open source.", "Runs in your browser."],
};

// The lighting example is open in its workspace, the rooms are calculated.
export async function prepare(api) {
    const { click, move, sleep } = api;
    await openExample(api, 19);
    await click(...WORKSPACE, 250);
    await sleep(700);
    await click(...LIGHTING, 250);
    await sleep(9000);
    await move(640, 300, 400);
    await sleep(600);
}

// A check run writes a picture of the window after each step.
const look = ({ mode, shot }, name) => mode === "check" ? shot("short-lux-" + name) : null;

export async function play(api) {
    const { say, glide, pull, sleep } = api;
    await say("hook", async () => { await glide(600, 290, 900); });
    await look(api, "hook");
    await say("map", async () => {
        await glide(480, 260, 900);
        await sleep(700);
        await glide(520, 405, 900);
        await sleep(400);
        await glide(500, 480, 700);
    });
    await say("result", async () => { await glide(900, 635, 900); });
    await look(api, "result");
    await say("move", async () => {
        await glide(...LAMP, 500);
        await pull(...LAMP, ...TO, 1300);
        await glide(TO[0] + 25, TO[1] + 30, 300);
        await sleep(900);
    });
    await look(api, "moved");
    await say("end", async () => { await glide(640, 420, 900); });
}
