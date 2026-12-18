// Short "Press, without a clamped part?": the control page of the electro-pneumatic press
// (example 5) in the simulation. The button does nothing until the selector switch has
// clamped the part; then the coil of the press picks up.
import { SIM, near, walk, openExample, TAB_Y, VIEW, FIT_PAGE, SIMULATION_TAB, RESET, WORKSPACE, SIMULATE, ORANGE, GREEN } from "./walk.mjs";

// The view: the page fitted in the Simulation workspace without its Timing diagram. The
// selector switch -S2, the push button -S3 and a place on no wire.
const AT = [400, 300];
const P = near(SIM, AT, 5);
const [S2, S3, REST] = [P(60, 80), P(120, 112), P(90, 130)];

export const start = "window";
export const before = ["window"];
export const views = { window: async () => {} };
export const PARTS = {
    page: { view: "window", from: [250, 222, 282, 445], to: [180, 400, 720, 1136] },
};
export const FOOTER = [1640, "openecraft.org"];
export const CAPTIONS = {
    hook: ["Press, without", "a clamped part?"],
    nothing: ["Click the button:", "nothing happens."],
    clamp: ["Clamp the part first.", "Its switch closes."],
    press: ["Now the button works:", "the press goes down."],
    end: ["That is an interlock.", "Test yours first."],
};

// The control page of the press in the Simulation workspace, near, at rest.
export async function prepare(api) {
    const { click, move, sleep, zoomAt } = api;
    await openExample(api, 5);
    await click(...WORKSPACE, 250);
    await sleep(700);
    await click(...SIMULATE, 250);
    await sleep(3000);
    // The Timing diagram makes room for the page.
    await click(308, 570, 250);
    await sleep(900);
    await click(90, 322, 250);
    await sleep(900);
    await click(90, 270, 250);
    await sleep(900);
    await click(90, 322, 250);
    await sleep(900);
    await click(VIEW, TAB_Y, 250);
    await sleep(500);
    await click(...FIT_PAGE, 250);
    await sleep(900);
    await click(SIMULATION_TAB, TAB_Y, 250);
    await sleep(500);
    await zoomAt(...AT, 5);
    await click(...RESET, 250);
    await sleep(600);
    await move(...REST, 400);
    await sleep(600);
}

// A check run writes a picture of the window after each step.
const look = ({ mode, shot }, name) => mode === "check" ? shot("short-interlock-" + name) : null;

export async function play(api) {
    const { say, tap, glide, shiftClick, sleep } = api;
    const { shows } = walk(api);
    await say("hook", async () => { await glide(REST[0] - 10, REST[1] + 20, 900); });
    await look(api, "hook");
    await say("nothing", async () => {
        await tap(...S3, 400);
        await glide(...REST, 300);
    });
    await look(api, "nothing");
    await say("clamp", async () => {
        await tap(...S2, 400);
        await glide(...P(84, 100), 300);
        await shows("the coil -MB1", P(60, 200), ORANGE, 8000);
        await look(api, "coil");
        await shows("the contact -BG1", P(119, 80), GREEN, 8000);
    });
    await look(api, "clamp");
    await say("press", async () => {
        await shiftClick(...S3, 300);
        await glide(...REST, 250);
        await look(api, "press");
    });
    await say("end", async () => { await glide(REST[0] + 10, REST[1] + 30, 900); });
}
