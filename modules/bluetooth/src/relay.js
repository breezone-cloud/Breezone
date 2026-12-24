// Breezone: passes on the BTHome sensors this device hears.
let queue = [];
let timer = null;
function flush() {
  timer = null;
  Shelly.emitEvent("breezone-bluetooth", queue);
  queue = [];
}
function heard(event, r) {
  if (event !== BLE.Scanner.SCAN_RESULT || !r || queue.length > 15) return;
  if (r.advData.indexOf("\xd2\xfc") < 0) return;
  queue.push([r.addr, btoa(r.advData), btoa(r.scanRsp || "")]);
  if (!timer) timer = Timer.set(100, false, flush);
}
let scan = { duration_ms: -1, active: false };
if (typeof BLE.Scanner.start === "function") BLE.Scanner.start(scan);
else BLE.Scanner.Start(scan);
if (typeof BLE.Scanner.subscribe === "function") BLE.Scanner.subscribe(heard);
else BLE.Scanner.Subscribe(heard);
