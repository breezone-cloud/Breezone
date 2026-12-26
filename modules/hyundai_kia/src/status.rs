//! What a car says, in one of two shapes: `vehicleStatus`, and the `Vehicle` tree of the recent
//! ones (« CCS2 »).

use breezone_module_sdk::Value;
use car::Car;

const SEATS: [&str; 4] = ["/Row1/Driver", "/Row1/Passenger", "/Row2/Left", "/Row2/Right"];

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).filter(|n| n.is_finite())
}

fn flag(v: &Value) -> Option<bool> {
    v.as_bool().or_else(|| number(v).map(|n| n != 0.0)).or_else(|| v.as_str()?.parse().ok())
}

/// A distance in km: its unit is 1 for km, 2 or 3 for miles.
fn km(value: &Value, unit: &Value) -> Option<f64> {
    let n = number(value)?;
    Some(if matches!(number(unit), Some(u) if u == 2.0 || u == 3.0) { n * 1.609_344 } else { n })
}

fn any(flags: impl Iterator<Item = Option<bool>>) -> Option<bool> {
    let known: Vec<bool> = flags.flatten().collect();
    (!known.is_empty()).then(|| known.contains(&true))
}

/// `Cabin.HVAC…` temperatures come as « 21 », « LO », « OFF »…; the older ones as « 0EH ».
pub fn code(celsius: f64) -> String {
    format!("{:02X}H", ((celsius - 14.0) * 2.0).round() as i64)
}

pub fn first(car: &mut Car, info: &Value) {
    let s = &info["vehicleStatus"];
    let ev = &s["evStatus"];
    let by = &ev["drvDistance"][0]["rangeByFuel"];
    let electric = number(&ev["batteryStatus"]);
    car.soc = electric.or(car.soc);
    let range = if by["evModeRange"].is_object() { &by["evModeRange"] } else { &by["totalAvailableRange"] };
    car.range = electric.and_then(|_| km(&range["value"], &range["unit"])).or(car.range);
    if electric.is_none() || (by["evModeRange"].is_object() && by["gasModeRange"].is_object()) {
        let left = if by["gasModeRange"].is_object() { &by["gasModeRange"] } else { &s["dte"] };
        car.fuel_range = km(&left["value"], &left["unit"]).or(car.fuel_range);
    }
    car.charging = electric.and_then(|_| flag(&ev["batteryCharge"])).or(car.charging);
    car.plugged = electric.and_then(|_| flag(&ev["batteryPlugin"])).or(car.plugged);
    let limits = ev["reservChargeInfos"]["targetSOClist"].as_array();
    car.limit = limits.and_then(|l| l.iter().find(|l| number(&l["plugType"]) == Some(1.0))).and_then(|l| number(&l["targetSOClevel"])).or(car.limit);
    car.remaining = electric.and_then(|_| number(&ev["remainTime2"]["atc"]["value"])).or(car.remaining);
    car.climate = flag(&s["airCtrlOn"]).or(car.climate);
    car.locked = flag(&s["doorLock"]).or(car.locked);
    let all = |v: &Value| v.as_object().into_iter().flatten().map(|(_, o)| flag(o)).collect::<Vec<_>>();
    car.doors_open = any(all(&s["doorOpen"]).into_iter().chain([flag(&s["trunkOpen"]), flag(&s["hoodOpen"])])).or(car.doors_open);
    car.windows_open = any(all(&s["windowOpen"]).into_iter()).or(car.windows_open);
    car.mileage = km(&info["odometer"]["value"], &info["odometer"]["unit"]).or(car.mileage);
}

pub fn recent(car: &mut Car, v: &Value) {
    let at = |path: &str| v.pointer(path).unwrap_or(&Value::Null);
    let seats = |of: &'static str, what: &'static str| SEATS.iter().map(move |s| format!("/Cabin/{of}{s}/{what}"));
    let (dte, unit) = (at("/Drivetrain/FuelSystem/DTE"), at("/Drivetrain/FuelSystem/DTE/Unit"));
    let electric = number(at("/Green/BatteryManagement/BatteryRemain/Ratio"));
    car.soc = electric.or(car.soc);
    if electric.is_some() {
        car.range = km(&dte["EV"], unit).or_else(|| km(&dte["Total"], unit)).or(car.range);
        let left = number(at("/Green/ChargingInformation/Charging/RemainTime"));
        car.remaining = left.or(car.remaining);
        car.charging = left.map(|l| l > 0.0).or(car.charging);
        car.plugged = flag(at("/Green/ChargingInformation/ConnectorFastening/State")).or(car.plugged);
        car.limit = number(at("/Green/ChargingInformation/TargetSoC/Standard")).or(car.limit);
        car.fuel_range = km(&dte["Total"], unit).zip(km(&dte["EV"], unit)).map(|(all, ev)| all - ev).filter(|r| *r > 1.0).or(car.fuel_range);
    } else {
        car.fuel_range = km(&dte["Total"], unit).or(car.fuel_range);
    }
    car.climate = number(at("/Cabin/HVAC/Row1/Driver/Blower/SpeedLevel")).map(|s| s > 0.0).or(car.climate);
    // A `Lock` of 0 is a locked door.
    let locks: Vec<Option<bool>> = seats("Door", "Lock").map(|p| flag(at(&p))).collect();
    if locks.iter().all(Option::is_some) {
        car.locked = Some(locks.iter().all(|l| *l == Some(false)));
    }
    car.doors_open = any(seats("Door", "Open").map(|p| flag(at(&p))).chain([flag(at("/Body/Trunk/Open")), flag(at("/Body/Hood/Open"))])).or(car.doors_open);
    car.windows_open = any(seats("Window", "Open").map(|p| flag(at(&p)))).or(car.windows_open);
    let outside = at("/Cabin/HVAC/OutsideTemperature");
    car.outside = number(&outside["Value"]).filter(|_| number(&outside["Unit"]) != Some(1.0)).or(car.outside);
    car.mileage = number(at("/Drivetrain/Odometer")).or(car.mileage);
}
