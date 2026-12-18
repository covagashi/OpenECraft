// The video "pump-station": a walk through the sixth example project: the plant
// structure after IEC 81346, the circuits of its two pumps, and the first two lines of
// its PLC program, written and tested in the simulation. Its steps, for record.mjs; its
// texts are pump-station.json.
import { FIT, SIM, near, walk, openExample, TAB_Y, VIEW, SIMULATION_TAB, SCHEMATIC, SIMULATE, CONTROL_PANE, PROGRAM_PANE, REPORT, ORANGE } from "./walk.mjs";

// The pages of the navigator, at the same height in both workspaces, and the reports
// once the navigator is at its end.
const PAGE = { 1.2: [110, 295], 2.1: [110, 354], 3.1: [110, 421], 3.2: [110, 463], 4.1: [110, 530], 4.2: [110, 572], 5.1: [110, 639] };
const REPORTS = { 6.2: [110, 572], 6.3: [110, 598], 6.4: [110, 624] };
// The views: a circuit, the circuit in the simulation.
const [CIRCUIT, LIVE] = [[452, 285], [517, 277]];
// The workspace menu stands behind the name of the page, which is long here.
const [WORKSPACE, ENTRY] = [[430, 12], 405];
// Close page tab of the View tab (its key, Ctrl+W, would close the browser's).
const CLOSE_TAB = [356, 64];
// The PLC program pane: its text, Apply. The pane Simulation control: Operate of the
// motor protection switch =P1+CAB1-Q1.
const [PROGRAM, APPLY, OPERATE] = [[1120, 330], [1131, 440], [1118, 352]];

export async function prepare(api) {
    const { setup } = walk(api);
    await setup();
    if (api.mode === "check") await api.shot("check-ready");
}

export async function play(api) {
    const { tap, fit, said, before, point, shows } = walk(api);
    const { say, click, move, key, type, sleep, zoomAt, scroll, shot, mode, lengths } = api;
    const check = async name => { if (mode === "check") { await sleep(400); await shot("check-" + name); } };
    const workspace = async ([, y], wait) => {
        await tap(...WORKSPACE);
        await sleep(500);
        await tap(ENTRY, y);
        await sleep(wait);
    };
    // The next page instead of the one in front: a tab row longer than the pane moves
    // the fitted page to the right (editor 0.1.6).
    const turn = async place => {
        await tap(...CLOSE_TAB);
        await tap(...place);
    };
    await say("intro", async () => {
        await move(520, 250, 800);
        await sleep(4000);
        await move(900, 450, 800);
        await sleep(5000);
        await move(1180, 300, 800);
    });
    const view = near(FIT, CIRCUIT, 8);
    await say("open", async () => {
        const until = said("open");
        await openExample(api, 6, 2200);
        await fit();
        await zoomAt(...CIRCUIT, 8);
        await move(120, 362, 500);
        await before(until, lengths.open * 1000 * 0.38);
        await point(view, [[50, 88, 5], [46, 76, 5], [170, 104, 4]], until);
    });
    await check("open");
    await say("overview", async () => {
        const until = said("overview");
        for (const y of [243, 320, 387, 496, 605]) { await move(60, y, 350); await sleep(350); }
        await tap(...PAGE[1.2]);
        await point(view, [[150, 52, 3], [116, 100, 3], [212, 112, 4]], until);
    });
    await check("overview");
    await say("pump1", async () => {
        const until = said("pump1");
        await tap(...PAGE[3.1]);
        await point(view, [[92, 84, 3], [92, 116, 2], [92, 144, 2], [90, 180, 2], [38, 180, 8]], until);
    });
    await check("pump1");
    await say("control", async () => {
        const until = said("control");
        await tap(...PAGE[3.2]);
        await point(view, [[68, 70, 4], [118, 70, 3], [168, 70, 3], [232, 130, 3], [250, 190, 3], [200, 160, 3]], until);
    });
    await check("control");
    await say("pump2", async () => {
        const until = said("pump2");
        await tap(...PAGE[4.1]);
        await point(view, [[40, 84, 2], [40, 108, 4]], until - lengths.pump2 * 1000 * 0.6);
        await turn(PAGE[4.2]);
        await point(view, [[70, 52, 3], [60, 94, 2], [104, 94, 3], [232, 130, 2], [232, 172, 3]], until);
    });
    await check("pump2");
    await say("analog", async () => {
        const until = said("analog");
        await turn(PAGE[5.1]);
        await point(view, [[52, 92, 6], [52, 54, 3], [110, 98, 2], [110, 134, 4]], until);
    });
    await check("analog");
    const live = near(SIM, LIVE, 5);
    await say("simulation", async () => {
        const until = said("simulation");
        await turn(PAGE[3.2]);
        await workspace(SIMULATE, 1800);
        await fit();
        await tap(SIMULATION_TAB, TAB_Y);
        await zoomAt(...LIVE, 5);
        await tap(...PROGRAM_PANE);
        await move(1120, 320, 400);
        await before(until, lengths.simulation * 1000 * 0.36);
        await move(1030, 540, 600);
        await sleep(1200);
        await move(1040, 600, 700);
        await before(until);
    });
    await check("simulation");
    await say("program", async () => {
        await sleep(1500);
        await click(...PROGRAM, 400);
        await type("Pump_1_on := Pump_1_ready AND Pump_1_water_level;", 25);
        await key("Enter");
        await type("Pump_1_fault := NOT Pump_1_ready;", 25);
        await check("typed");
        await click(...APPLY, 500);
        await move(1110, 520, 500);
    });
    await check("program");
    await say("run", async () => {
        const until = said("run");
        await move(...live(260, 180), 600);
        await before(until, lengths.run * 1000 * 0.72);
        await click(...live(160, 60), 400);
        await move(...live(180, 110), 400);
        await shows("the coil -Q2", live(240, 200), ORANGE, 8000);
        await move(...live(258, 170), 500);
        if (mode === "check") await check("running");
        await before(until, lengths.run * 1000 * 0.22);
        await tap(...PAGE[3.1]);
        await move(...live(100, 150), 400);
        await before(until);
    });
    await check("motor");
    await say("fault", async () => {
        const until = said("fault");
        await tap(...PAGE[3.2]);
        await tap(...CONTROL_PANE);
        await click(...OPERATE, 400);
        await move(...live(90, 110), 500);
        await shows("the lamp -P1", live(300, 200), ORANGE, 8000);
        await before(until, lengths.fault * 1000 * 0.5);
        await move(...live(258, 170), 500);
        await sleep(1200);
        await move(...live(318, 190), 500);
        await before(until);
    });
    await check("fault");
    await say("reports", async () => {
        const until = said("reports"), length = lengths.reports * 1000;
        await workspace(SCHEMATIC, 900);
        await scroll(100, 560, 400);
        if (mode === "check") await check("navigator");
        await tap(VIEW, TAB_Y);
        await turn(REPORTS[6.2]);
        await sleep(300);
        await fit();
        await zoomAt(...REPORT, 12);
        await move(560, 400, 400);
        await before(until, length * 0.54);
        if (mode === "check") await check("plc-assignment");
        await turn(REPORTS[6.3]);
        await move(560, 400, 400);
        await before(until, length * 0.3);
        if (mode === "check") await check("plug-diagram");
        await turn(REPORTS[6.4]);
        await move(560, 460, 400);
        await before(until);
    });
    await check("terminal-diagram");
    await say("outro", async () => {
        await sleep(1000);
        await scroll(100, 400, -400);
        await tap(...PAGE[1.2]);
        await sleep(400);
        await fit();
        await move(780, 560, 700);
    });
    await check("end");
}
