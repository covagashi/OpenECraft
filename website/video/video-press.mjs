// The video "press": a walk through the fifth example project, an electro-pneumatic
// press: its pneumatic circuit, its control circuit with the interlock, both run in the
// simulation, and the reports of the fluid side. Its steps, for record.mjs; its texts
// are press.json. Nothing is drawn: the example is opened from the start page.
import { FIT, SIM, near, walk, openExample, TAB_Y, SIMULATION_TAB, SCHEMATIC, SIMULATE, REPORT, ORANGE, GREEN } from "./walk.mjs";

// The pages of the navigator, at the same height in both workspaces.
const PAGE = { 2: [90, 270], 4: [90, 322], 5: [100, 348], 7: [90, 400], 8: [90, 426] };
// The views: a whole circuit, the valve and the cylinders of the clamping axis nearer,
// the circuit in the simulation.
const [CIRCUIT, AXIS, LIVE] = [[452, 285], [420, 330], [517, 277]];

export async function prepare(api) {
    const { setup } = walk(api);
    await setup();
    if (api.mode === "check") await api.shot("check-ready");
}

export async function play(api) {
    const { tap, fit, workspace, said, before, point, shows } = walk(api);
    const { say, click, shiftClick, move, sleep, zoomAt, shot, mode, lengths } = api;
    const check = async name => { if (mode === "check") { await sleep(400); await shot("check-" + name); } };
    await say("intro", async () => {
        await move(520, 250, 800);
        await sleep(3000);
        await move(900, 450, 800);
        await sleep(6000);
        await move(900, 648, 800);
    });
    const whole = near(FIT, CIRCUIT, 6), axis = near(whole, AXIS, 9);
    await say("open", async () => {
        const until = said("open");
        await openExample(api, 5, 2200);
        await fit();
        await zoomAt(...CIRCUIT, 6);
        await point(whole, [[52, 226, 4], [52, 196, 6], [38, 166, 3], [80, 154, 2], [180, 154, 3]], until);
    });
    await check("open");
    await say("valve", async () => {
        const until = said("valve");
        await zoomAt(...AXIS, 9);
        await point(axis, [[74, 126, 6], [88, 106, 2], [104, 104, 2], [76, 80, 3], [122, 80, 5]], until);
    });
    await check("valve");
    await say("cylinders", async () => {
        const until = said("cylinders");
        await zoomAt(...AXIS, -9);
        await point(whole, [[74, 48, 4], [174, 48, 3], [78, 62, 4], [118, 98, 4]], until);
    });
    await check("cylinders");
    await say("control", async () => {
        const until = said("control");
        await tap(...PAGE[4]);
        await sleep(500);
        await point(whole, [[34, 46, 4], [52, 88, 4], [52, 208, 3], [46, 212, 6]], until);
    });
    await check("control");
    await say("interlock", async () => {
        const until = said("interlock");
        await point(whole, [[126, 60, 2], [126, 208, 3], [128, 88, 4], [128, 118, 3], [128, 150, 4], [134, 110, 7]], until);
    });
    await check("interlock");
    const live = near(SIM, LIVE, 5);
    await say("simulation", async () => {
        const until = said("simulation");
        await workspace(SIMULATE, 1800);
        await fit();
        await tap(SIMULATION_TAB, TAB_Y);
        await zoomAt(...LIVE, 5);
        await move(...live(140, 60), 500);
        await before(until, lengths.simulation * 1000 * 0.42);
        await click(...live(120, 112), 500);
        await sleep(300);
        await move(...live(146, 130), 500);
        await before(until, 3500);
        await move(...live(128, 90), 500);
        await before(until);
    });
    await check("simulation");
    await say("clamp", async () => {
        const until = said("clamp");
        await click(...live(60, 80), 400);
        await move(...live(80, 110), 400);
        await shows("the coil -MB1", live(60, 200), ORANGE, 8000);
        await before(until, lengths.clamp * 1000 * 0.66);
        await tap(...PAGE[2]);
        await point(live, [[66, 128, 3], [72, 100, 3], [118, 100, 2], [124, 46, 3]], until);
    });
    await check("clamp");
    await say("stroke", async () => {
        const until = said("stroke");
        await tap(...PAGE[4]);
        await move(...live(134, 84), 500);
        await before(until, lengths.stroke * 1000 * 0.78);
        await shiftClick(...live(120, 112), 400);
        await move(...live(142, 190), 400);
        await shows("the coil -MB2", live(120, 200), ORANGE, 5000);
        if (mode === "check") await shot("check-stroke-down");
        await move(...live(142, 150), 500);
        await shows("the contact -BG2", live(119, 144), GREEN, 8000);
        if (mode === "check") await shot("check-stroke-bottom");
        await before(until, lengths.stroke * 1000 * 0.25);
        await tap(...PAGE[2]);
        await move(...live(170, 60), 400);
        await before(until);
    });
    await check("stroke");
    await say("estop", async () => {
        const until = said("estop");
        await tap(...PAGE[4]);
        await move(...live(28, 56), 400);
        await before(until, lengths.estop * 1000 * 0.84);
        await click(...live(40, 40), 300);
        await move(...live(90, 190), 500);
        if (mode === "check") await check("estop-off");
        await before(until, lengths.estop * 1000 * 0.64);
        await tap(...PAGE[2]);
        await point(live, [[100, 62, 3], [200, 62, 3], [150, 120, 4]], until);
    });
    await check("estop");
    await say("reports", async () => {
        const until = said("reports"), length = lengths.reports * 1000;
        await workspace(SCHEMATIC, 900);
        await tap(...PAGE[5]);
        await sleep(300);
        await fit();
        await zoomAt(...REPORT, 12);
        await move(560, 330, 400);
        await before(until, length * 0.52);
        if (mode === "check") await check("cross-reference");
        await tap(...PAGE[7]);
        await move(560, 400, 400);
        await before(until, length * 0.28);
        if (mode === "check") await check("hose-list");
        await tap(...PAGE[8]);
        await move(560, 330, 400);
        await before(until);
    });
    await check("groups");
    await say("outro", async () => {
        await sleep(1200);
        await tap(...PAGE[2]);
        await sleep(400);
        await fit();
        await move(780, 560, 700);
    });
    await check("end");
}
