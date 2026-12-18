// Short "Electrical CAD can do houses, too": the office building of the example "Office
// building with roof, stair and installation" in 3D: turned until the solar panels
// on its rear roof show.
import { openExample } from "./walk.mjs";

// The workspace menu stands behind the name of the page.
const WORKSPACE_AT = [430, 12];

export const start = "window";
export const before = ["window"];
export const views = { window: async () => {} };
export const PARTS = {
    house: { view: "window", from: [370, 245, 430, 420], to: [20, 440, 1040, 1016] },
};
export const FOOTER = [1600, "openecraft.org"];
export const CAPTIONS = {
    hook: ["Electrical CAD", "can do houses, too."],
    outside: ["Walls, roof,", "solar panels on top."],
    planned: ["Inverter and lightning", "protection: planned, too."],
    end: ["Free. Open source.", "Runs in your browser."],
};

// The site in 3D, without the Messages pane, near the office building.
export async function prepare(api) {
    const { click, move, twice, sleep } = api;
    await openExample(api, 16, 6000);
    await click(...WORKSPACE_AT, 250);
    await sleep(700);
    await click(WORKSPACE_AT[0] - 16, 65, 250);
    await sleep(3500);
    // The Messages pane makes room for the view.
    await click(1000, 598, 250);
    await sleep(500);
    await click(1032, 546, 250);
    await sleep(800);
    await click(60, 509, 250);
    await sleep(1500);
    await click(858, 75, 250);
    await sleep(600);
    await click(862, 137, 250);
    await sleep(9000);
    // Look at the house, twice: each time it comes nearer.
    await twice(735, 475);
    await twice(612, 448);
    await move(420, 600, 400);
    await sleep(600);
}

// A check run writes a picture of the window after each step.
const look = ({ mode, shot }, name) => mode === "check" ? shot("short-house-" + name) : null;

export async function play(api) {
    const { say, pull } = api;
    await say("hook", async () => { await pull(420, 600, 450, 602, 1500); });
    await look(api, "hook");
    await say("outside", async () => { await pull(450, 602, 760, 600, 2400); });
    await look(api, "outside");
    await say("planned", async () => { await pull(420, 600, 500, 606, 3000); });
    await look(api, "planned");
    await say("end", async () => { await pull(500, 606, 430, 600, 2600); });
}
