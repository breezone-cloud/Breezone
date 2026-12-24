// The Bluetooth of a Mac as a relay for the `bluetooth` module, to try it without an ESP32: this
// speaks the native API of an ESPHome proxy (in clear) and passes on the advertisements heard.
//
//   swift scripts/bluetooth-relay.swift            # then add the Bluetooth module with 127.0.0.1:6053
//   swift scripts/bluetooth-relay.swift --sample   # three invented sensors besides those heard
//   swift scripts/bluetooth-relay.swift 6054       # another port
//
// macOS asks once whether the terminal may use Bluetooth. It hides the addresses: each device gets
// one worked out from the identifier macOS gives it, the same on this Mac only. An encrypted sensor
// that does not give its address itself cannot be read this way. Listens on this Mac only.
import CoreBluetooth
import Foundation
import Network

setvbuf(stdout, nil, _IOLBF, 0)

func varint(_ value: UInt64) -> Data {
  var (v, out) = (value, Data())
  while v > 0x7f { out.append(UInt8(v & 0x7f) | 0x80); v >>= 7 }
  out.append(UInt8(v))
  return out
}
func field(_ n: UInt64, _ v: UInt64) -> Data { varint(n << 3) + varint(v) }
func field(_ n: UInt64, _ d: Data) -> Data { varint(n << 3 | 2) + varint(UInt64(d.count)) + d }
func field(_ n: UInt64, _ s: String) -> Data { field(n, Data(s.utf8)) }
func frame(_ kind: UInt64, _ message: Data = Data()) -> Data { Data([0]) + varint(UInt64(message.count)) + varint(kind) + message }

/// Reads a varint of `d` (indices from 0); nil when it is not all there.
func readVarint(_ d: [UInt8], _ i: inout Int) -> UInt64? {
  var v: UInt64 = 0
  for shift in stride(from: 0, to: 63, by: 7) {
    guard i < d.count else { return nil }
    v |= UInt64(d[i] & 0x7f) << UInt64(shift)
    i += 1
    if d[i - 1] & 0x80 == 0 { return v }
  }
  return nil
}

final class Client {
  let connection: NWConnection
  var buffer: [UInt8] = []
  var listening = false
  init(_ c: NWConnection) { connection = c }

  func send(_ d: Data) { connection.send(content: d, completion: .contentProcessed { _ in }) }

  func receive(_ over: @escaping () -> Void) {
    connection.receive(minimumIncompleteLength: 1, maximumLength: 4096) { data, _, done, error in
      self.buffer += data ?? Data()
      while let kind = self.next() { self.answer(kind) }
      if done || error != nil { self.connection.cancel(); over() } else { self.receive(over) }
    }
  }

  /// The kind of the next whole message; what it says does not matter here.
  func next() -> UInt64? {
    guard let first = buffer.first else { return nil }
    guard first == 0 else { print("A client asks for encryption: leave the key empty."); connection.cancel(); buffer = []; return nil }
    var i = 1
    guard let length = readVarint(buffer, &i), let kind = readVarint(buffer, &i), length < 65536, buffer.count >= i + Int(length) else { return nil }
    buffer.removeFirst(i + Int(length))
    return kind
  }

  func answer(_ kind: UInt64) {
    switch kind {
    case 1: send(frame(2, field(1, 1) + field(2, 10) + field(4, "mac")))
    case 5: send(frame(6)); connection.cancel()
    case 7: send(frame(8))
    // Its features: passive scan, raw advertisements.
    case 9: send(frame(10, field(2, "mac") + field(4, "2026.1.0") + field(6, "Mac") + field(13, "Mac") + field(15, 0b100001)))
    case 11: send(frame(19))
    case 66: listening = true; print("Breezone is listening")
    default: break
    }
  }
}

final class Relay: NSObject, CBCentralManagerDelegate {
  var central: CBCentralManager!
  var clients: [ObjectIdentifier: Client] = [:]
  var known = Set<UInt64>()

  func start() { central = CBCentralManager(delegate: self, queue: .main) }

  func centralManagerDidUpdateState(_ c: CBCentralManager) {
    guard c.state == .poweredOn else { return print("Bluetooth is off, or not allowed for this terminal (System Settings › Privacy & Security › Bluetooth)") }
    c.scanForPeripherals(withServices: nil, options: [CBCentralManagerScanOptionAllowDuplicatesKey: true])
    print("Listening to Bluetooth")
  }

  func centralManager(_ c: CBCentralManager, didDiscover p: CBPeripheral, advertisementData a: [String: Any], rssi: NSNumber) {
    var data = Data()
    for (uuid, d) in a[CBAdvertisementDataServiceDataKey] as? [CBUUID: Data] ?? [:] where uuid.data.count == 2 && d.count < 250 {
      data += Data([UInt8(d.count + 3), 0x16]) + uuid.data.reversed() + d
    }
    if let d = a[CBAdvertisementDataManufacturerDataKey] as? Data, d.count < 250 { data += Data([UInt8(d.count + 1), 0xff]) + d }
    if let n = a[CBAdvertisementDataLocalNameKey] as? String, n.utf8.count < 250 { data += Data([UInt8(n.utf8.count + 1), 0x09]) + Data(n.utf8) }
    let services = (a[CBAdvertisementDataServiceUUIDsKey] as? [CBUUID] ?? []).filter { $0.data.count == 2 }.prefix(20)
    if !services.isEmpty { data += Data([UInt8(services.count * 2 + 1), 0x03]) + services.reduce(Data()) { $0 + $1.data.reversed() } }
    guard !data.isEmpty else { return }
    // A local address (second bit of its first byte), from the identifier of macOS.
    let id = withUnsafeBytes(of: p.identifier.uuid) { Array($0.prefix(6)) }
    let address = id.reduce(UInt64(0)) { $0 << 8 | UInt64($1) } | 0x0200_0000_0000
    pass(address, data, rssi.intValue)
  }

  func pass(_ address: UInt64, _ data: Data, _ rssi: Int) {
    for (mark, format) in [([0x16, 0xd2, 0xfc], "BTHome"), ([0x16, 0x95, 0xfe], "Xiaomi"), ([0xff, 0x88, 0xec], "Govee")] as [([UInt8], String)] {
      if data.range(of: Data(mark)) != nil, known.insert(address).inserted { print(String(format: "%@ device %012llX", format, address)) }
    }
    let one = field(1, address) + field(2, UInt64(rssi < 0 ? -rssi * 2 - 1 : rssi * 2)) + field(4, data)
    let message = frame(93, field(1, one))
    for c in clients.values where c.listening { c.send(message) }
  }
}

let arguments = CommandLine.arguments.dropFirst()
let port = arguments.compactMap(UInt16.init).first ?? 6053
let relay = Relay()
let parameters = NWParameters.tcp
parameters.requiredLocalEndpoint = .hostPort(host: "127.0.0.1", port: NWEndpoint.Port(rawValue: port)!)
let listener = try NWListener(using: parameters)
listener.newConnectionHandler = { c in
  let client = Client(c)
  relay.clients[ObjectIdentifier(client)] = client
  c.start(queue: .main)
  client.receive { relay.clients[ObjectIdentifier(client)] = nil }
}
listener.stateUpdateHandler = { state in
  switch state {
  case .ready: print("Relay on 127.0.0.1:\(port)")
  case .failed(let e): print("Port \(port): \(e)"); exit(1)
  default: break
  }
}
listener.start(queue: .main)
relay.start()

if arguments.contains("--sample") {
  var packet: UInt8 = 0
  Timer.scheduledTimer(withTimeInterval: 5, repeats: true) { _ in
    packet &+= 1
    let t = Int16(2100 + 50 * sin(Double(packet) / 10))
    let name = { (n: String) in Data([UInt8(n.utf8.count + 1), 0x09]) + Data(n.utf8) }
    // Temperature, humidity; a door that opens for 30 s every minute.
    let air = Data([0x40, 0x00, packet, 0x01, 87, 0x02, UInt8(truncatingIfNeeded: t), UInt8(truncatingIfNeeded: t >> 8), 0x2e, 48])
    let door = Data([0x44, 0x00, packet, 0x01, 100, 0x2d, packet / 6 % 2])
    for (address, d, n) in [(UInt64(0x0200_0000_0001), air, "Sample"), (0x0200_0000_0002, door, "SBDW-002C")] {
      relay.pass(address, Data([UInt8(d.count + 3), 0x16, 0xd2, 0xfc]) + d + name(n), -60)
    }
    // A Xiaomi thermometer (LYWSDCGQ).
    let tenths = UInt16(t / 10)
    let mi = Data([0x40, 0x20, 0xaa, 0x01, packet, 0x0d, 0x10, 0x04, UInt8(tenths & 0xff), UInt8(tenths >> 8), 0xf4, 0x01])
    relay.pass(0x0200_0000_0003, Data([UInt8(mi.count + 3), 0x16, 0x95, 0xfe]) + mi, -60)
  }
}
RunLoop.main.run()
