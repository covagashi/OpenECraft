// Short "This is what light looks like": the example "Office lighting" in 3D: the
// illuminance of floors, walls and desks in the colours of the legend, turned.
import { openExample, WORKSPACE } from "./walk.mjs";

const LIGHTING = [318, 214];

export const start = "window";
export const before = ["window"];
export const views = { window: async () => {} };
export const PARTS = {
    rooms: { view: "window", from: [380, 180, 480, 390], to: [20, 420, 1040, 845] },
    legend: { view: "window", from: [906, 338, 86, 236], to: [465, 1295, 150, 412] },
};
export const FOOTER = [1780, "openecraft.org"];
export const CAPTIONS = {
    hook: ["This is what", "light looks like."],
    walls: ["Floors, walls, desks:", "coloured by lux."],
    turn: ["Turn it. Find", "the dark places."],
    end: ["Free. Open source.", "Runs in your browser."],
};

// The rooms of the example in 3D, calculated.
export async function prepare(api) {
    const { click, move, sleep } = api;
    await openExample(api, 19);
    await click(...WORKSPACE, 250);
    await sleep(700);
    await click(...LIGHTING, 250);
    await sleep(8000);
    await click(925, 88, 250);
    await sleep(6000);
    await move(800, 540, 400);
    await sleep(600);
}

// A check run writes a picture of the window after each step.
const look = ({ mode, shot }, name) => mode === "check" ? shot("short-light3d-" + name) : null;

export async function play(api) {
    const { say, glide, pull, sleep } = api;
    await say("hook", async () => { await pull(800, 540, 740, 535, 1300); });
    await look(api, "hook");
    await say("walls", async () => {
        await pull(760, 540, 690, 545, 2600);
        await glide(620, 400, 500);
    });
    await look(api, "walls");
    await say("turn", async () => { await pull(500, 540, 720, 520, 2600); });
    await look(api, "turn");
    await say("end", async () => { await pull(720, 540, 660, 545, 2500); });
}
