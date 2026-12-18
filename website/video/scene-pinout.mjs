// Short "Which pin is which?": the window Plugs of the example "Connectors, pin-outs and
// ribbon cables": the mating faces of an M12 plug with the colours of its wires, then
// other plugs of the project.
import { openExample } from "./walk.mjs";

// The list of the plugs and the entries of the D-sub plug and of the one of the
// ribbon cable.
const [LIST, DSUB, RIBBON] = [[877, 229], [853, 354], [853, 380]];

export const start = "window";
export const before = ["window"];
export const views = { window: async () => {} };
export const PARTS = {
    faces: { view: "window", from: [786, 212, 468, 345], to: [20, 440, 1040, 767] },
};
export const FOOTER = [1400, "openecraft.org"];
export const CAPTIONS = {
    hook: ["Which pin", "is which?"],
    mirror: ["Pin side and socket side", "are mirrored."],
    faces: ["Both faces, with the", "colour of every wire."],
    more: ["Round, D-sub", "or ribbon cable."],
    end: ["Free. Open source.", "Runs in your browser."],
};

// The window Plugs is open with the first plug.
export async function prepare(api) {
    const { click, move, sleep } = api;
    await openExample(api, 12);
    await click(268, 37, 250);
    await sleep(800);
    await click(598, 75, 250);
    await sleep(2500);
    await move(1000, 300, 400);
    await sleep(600);
}

// A check run writes a picture of the window after each step.
const look = ({ mode, shot }, name) => mode === "check" ? shot("short-pinout-" + name) : null;

export async function play(api) {
    const { say, glide, tap, sleep } = api;
    await say("hook", async () => { await glide(1010, 320, 900); });
    await look(api, "hook");
    await say("mirror", async () => {
        await glide(932, 396, 600);
        await sleep(900);
        await glide(1114, 396, 800);
    });
    await say("faces", async () => { await glide(1002, 300, 900); });
    await say("more", async () => {
        await tap(...LIST, 300);
        await look(api, "list");
        await tap(...DSUB, 300);
        await glide(1010, 470, 250);
        await look(api, "dsub");
        await sleep(500);
        await tap(...LIST, 300);
        await tap(...RIBBON, 300);
        await glide(1010, 470, 250);
    });
    await look(api, "more");
    await say("end", async () => { await glide(1010, 330, 900); });
}
