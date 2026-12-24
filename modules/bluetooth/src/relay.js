// Breezone: passes on the Bluetooth sensors this device hears.
let queue = [];
let timer = null;
// How their data (BTHome, Xiaomi, scales, plants, Govee, Inkbird), then their names begin.
let marks = [
  "\x16\xd2\xfc", "\x16\x95\xfe", "\x16\x1d\x18", "\x16\x1b\x18", "\x16\x50\xfd",
  "\xff\x88\xec", "\xff\x88\xef", "\xff\x03\x88", "\xff\x43\x88", "\xff\x01\x88", "\xff\x49\x24", "\xff\x54\x32",
  "\x09GV", "\x09Govee_H5", "\x09B5178", "\x09TP3", "\x09TP59", "\x09TP9",
  "\x04\x09sps", "\x04\x09tps", "\x05\x09iBBQ", "\x05\x09xBBQ", "\x09ibs-", "\x09IBS-", "\x09ith-", "\x09ITH-",
];
function flush() {
  timer = null;
  Shelly.emitEvent("breezone-bluetooth", queue);
  queue = [];
}
function heard(event, r) {
  if (event !== BLE.Scanner.SCAN_RESULT || !r || queue.length > 15) return;
  let all = r.advData + (r.scanRsp || "");
  let i = 0;
  while (i < marks.length && all.indexOf(marks[i]) < 0) i++;
  if (i === marks.length) return;
  queue.push([r.addr, btoa(r.advData), btoa(r.scanRsp || "")]);
  if (!timer) timer = Timer.set(100, false, flush);
}
// Active: some sensors give their name and their measures only when asked.
let scan = { duration_ms: -1, active: true };
// The first names first: some firmwares have the later ones without doing anything of them.
if (typeof BLE.Scanner.Start === "function") BLE.Scanner.Start(scan);
else BLE.Scanner.start(scan);
if (typeof BLE.Scanner.Subscribe === "function") BLE.Scanner.Subscribe(heard);
else BLE.Scanner.subscribe(heard);
