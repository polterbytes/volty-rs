use super::name_cache::NameCache;
use crate::state::DeviceState;
use std::collections::{HashMap, HashSet};
use std::ffi::CString;
use volty_battery::{
    trace_enabled, BatteryProvider, DeviceId, DeviceLabel, ProviderEvent, ProviderPoll, ScanMode,
    SinkClosed, SourceReading,
};
use volty_hid::{
    enumerate_hid_interfaces, is_direct_only_hidpp, resolve_hid_device, stable_interface_keys,
    BatteryProtocol, G502XPlusUnitId, HidInterfaceInfo, HidppError, ProtocolDeviceReading,
};

type Sink<'a> = &'a mut dyn FnMut(ProviderEvent) -> Result<(), SinkClosed>;

const DIRECT_DEVICE_INDEX: u8 = 0xff;

/// HID battery source: enumerates interfaces, resolves them through the
/// `volty-hid` catalog, and probes receiver slots. Device identity is
/// path-independent, so cached state survives USB re-enumeration.
pub struct HidProvider {
    state: Option<DeviceState>,
    names: NameCache,
    units: HashMap<DeviceId, (CString, G502XPlusUnitId)>,
}

impl HidProvider {
    pub fn new(state: Option<DeviceState>) -> Self {
        Self {
            state,
            names: NameCache::default(),
            units: HashMap::new(),
        }
    }
}

pub(super) fn hid_device_id(interface_key: &str, device_index: u8) -> DeviceId {
    DeviceId::new(format!("hid:{interface_key}#{device_index}"))
}

/// Identifies numbered slots that older scans recorded for a wired HID++ device.
pub(crate) fn is_invalid_hidpp_slot(identity: &str) -> bool {
    let Some((interface, index)) = identity
        .strip_prefix("hid:")
        .and_then(|id| id.rsplit_once('#'))
    else {
        return false;
    };
    let mut fields = interface.split(':');
    let (Some(vid), Some(pid), Some("ff00"), Some("0002")) =
        (fields.next(), fields.next(), fields.nth(1), fields.next())
    else {
        return false;
    };
    matches!(index, "1" | "2" | "3" | "4" | "5" | "6")
        && u16::from_str_radix(vid, 16)
            .ok()
            .zip(u16::from_str_radix(pid, 16).ok())
            .is_some_and(|(vid, pid)| is_direct_only_hidpp(vid, pid))
}

fn slot_qualifier(device_index: u8) -> String {
    if device_index == DIRECT_DEVICE_INDEX {
        "direct".to_owned()
    } else {
        format!("slot {device_index}")
    }
}

impl BatteryProvider for HidProvider {
    fn poll(&mut self, mode: ScanMode, sink: Sink<'_>) -> Result<ProviderPoll, SinkClosed> {
        let mut outcome = ProviderPoll::default();
        let interfaces = match enumerate_hid_interfaces() {
            Ok(interfaces) => interfaces,
            Err(error) => {
                outcome.errors.push(format!("HID discovery: {error}"));
                Vec::new()
            }
        };
        let keys = stable_interface_keys(&interfaces);
        self.units.retain(|id, (path, _)| {
            let still_present = interfaces.iter().any(|interface| interface.path == *path);
            if !still_present || mode == ScanMode::Discover {
                self.names.forget(id);
                return false;
            }
            true
        });
        let mut probes = Vec::new();
        for (interface, key) in interfaces.iter().zip(&keys) {
            self.plan_interface(interface, key, mode, sink, &mut outcome, &mut probes)?;
        }
        // Prefer wired G502 readings, then remembered slots across all receivers.
        // Stable ordering preserves recency within each receiver.
        probes.sort_by_key(SlotProbe::priority);
        let mut reported = HashSet::new();
        for probe in probes {
            self.query_slot(&probe, sink, &mut outcome, &mut reported)?;
        }
        Ok(outcome)
    }
}

impl HidProvider {
    fn plan_interface<'a>(
        &mut self,
        interface: &'a HidInterfaceInfo,
        key: &'a str,
        mode: ScanMode,
        sink: Sink<'_>,
        outcome: &mut ProviderPoll,
        probes: &mut Vec<SlotProbe<'a>>,
    ) -> Result<(), SinkClosed> {
        match resolve_hid_device(interface) {
            Ok(Some(device)) => {
                outcome.recognised += 1;
                let protocol = device.protocol();
                let fallback_name = interface
                    .product_string
                    .as_deref()
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| device.name());
                if trace_enabled() {
                    sink(ProviderEvent::Trace(format!(
                        "HID discovery matched {fallback_name:?} to {} using {} (VID=0x{:04x}, PID=0x{:04x}, usage_page={:?}, usage={:?}, interface={})",
                        device.name(),
                        protocol.name(),
                        interface.vendor_id,
                        interface.product_id,
                        interface.usage_page,
                        interface.usage,
                        interface.interface_number
                    )))?;
                }
                let (known_indices, device_indices) =
                    self.device_indices(key, protocol.device_indices(interface), mode, sink)?;
                for device_index in device_indices {
                    probes.push(SlotProbe {
                        interface,
                        protocol,
                        fallback_name,
                        key,
                        device_index,
                        was_known_slot: known_indices.contains(&device_index),
                        mode,
                    });
                }
                Ok(())
            }
            Ok(None) => {
                if trace_enabled() {
                    sink(ProviderEvent::Trace(format!(
                        "HID discovery skipped an unsupported interface (VID=0x{:04x}, PID=0x{:04x}, usage_page={:?}, usage={:?}, interface={}): no supported HID protocol matched its interface metadata",
                        interface.vendor_id,
                        interface.product_id,
                        interface.usage_page,
                        interface.usage,
                        interface.interface_number
                    )))?;
                }
                Ok(())
            }
            Err(error) => {
                outcome.errors.push(format!(
                    "Ambiguous HID backend match for {:04x}:{:04x}: {error}",
                    interface.vendor_id, interface.product_id
                ));
                Ok(())
            }
        }
    }

    /// Returns the slots already known for this interface and the slots to probe.
    fn device_indices(
        &mut self,
        key: &str,
        candidates: &[u8],
        mode: ScanMode,
        sink: Sink<'_>,
    ) -> Result<(Vec<u8>, Vec<u8>), SinkClosed> {
        let mut known_indices = match self
            .state
            .as_ref()
            .map(|state| state.known_device_indices(key, candidates))
        {
            Some(Ok(indices)) => indices,
            Some(Err(error)) => {
                self.disable_state(
                    &format!(
                        "Could not read discovery state; continuing with a full scan: {error}"
                    ),
                    sink,
                )?;
                Vec::new()
            }
            None => Vec::new(),
        };
        for &device_index in candidates {
            if self.names.is_known(&hid_device_id(key, device_index))
                && !known_indices.contains(&device_index)
            {
                known_indices.push(device_index);
            }
        }

        let device_indices = if mode == ScanMode::Refresh && !known_indices.is_empty() {
            known_indices.clone()
        } else {
            DeviceState::ordered_device_indices(&known_indices, candidates)
        };
        Ok((known_indices, device_indices))
    }

    fn disable_state(&mut self, warning: &str, sink: Sink<'_>) -> Result<(), SinkClosed> {
        self.state = None;
        sink(ProviderEvent::Warning(warning.to_owned()))
    }

    fn query_slot(
        &mut self,
        probe: &SlotProbe<'_>,
        sink: Sink<'_>,
        outcome: &mut ProviderPoll,
        reported: &mut HashSet<DeviceId>,
    ) -> Result<(), SinkClosed> {
        let id = hid_device_id(probe.key, probe.device_index);
        if self
            .units
            .get(&id)
            .is_some_and(|(path, _)| *path != probe.interface.path)
        {
            self.units.remove(&id);
            self.names.forget(&id);
        }
        let cached_name = self.names.get(&id).map(str::to_owned);
        let was_known = cached_name.is_some() || probe.was_known_slot;
        let reading = match cached_name {
            Some(name) => probe
                .protocol
                .query_battery(probe.interface, probe.device_index)
                .map(|battery| (battery, name, None, false)),
            None => probe
                .protocol
                .query_device(probe.interface, probe.device_index)
                .map(|device| {
                    let ProtocolDeviceReading {
                        name: queried_name,
                        battery,
                        g502_x_plus_unit_id,
                    } = device;
                    if let Some(unit_id) = g502_x_plus_unit_id {
                        self.units
                            .insert(id.clone(), (probe.interface.path.clone(), unit_id));
                    }
                    let (name, name_error) =
                        self.names.resolve(id.clone(), probe.fallback_name, || {
                            queried_name.map_err(|error| error.to_string())
                        });
                    (battery, name, name_error, true)
                }),
        };

        match reading {
            Ok((battery, name, name_error, name_was_queried)) => {
                let newly_known = self.names.remember_device(id.clone());
                let unit = self.units.get(&id).map(|&(_, unit)| unit);
                let label = if unit.is_some() {
                    DeviceLabel::new("G502 X PLUS")
                } else {
                    DeviceLabel::new(name).with_qualifier(slot_qualifier(probe.device_index))
                };
                if let Some(unit) = unit {
                    let reading = SourceReading {
                        id: DeviceId::new(format!("hid:g502-x-plus:{unit}")),
                        label: label.clone(),
                        battery,
                    };
                    if reported.insert(reading.id.clone()) {
                        sink(ProviderEvent::Reading(reading))?;
                        outcome.readings += 1;
                    }
                } else {
                    sink(ProviderEvent::Reading(SourceReading {
                        id: id.clone(),
                        label: label.clone(),
                        battery,
                    }))?;
                    outcome.readings += 1;
                }
                // Recency only steers scan order, so persist it once per session instead of every poll.
                let state_error = self
                    .state
                    .as_mut()
                    .filter(|_| newly_known)
                    .and_then(|state| state.record(probe.key, probe.device_index).err());
                if let Some(error) = state_error {
                    self.disable_state(
                        &format!(
                            "Could not update discovery state; continuing with full scans: {error}"
                        ),
                        sink,
                    )?;
                }
                if name_was_queried && unit.is_none() {
                    sink(ProviderEvent::DeviceName {
                        id,
                        label,
                        error: name_error,
                    })?;
                }
            }
            Err(error) => {
                self.names.forget(&id);
                self.units.remove(&id);
                let empty_discovery_slot = probe.mode == ScanMode::Discover
                    && !was_known
                    && matches!(
                        error.downcast_ref::<HidppError>(),
                        Some(HidppError::Timeout)
                    );
                if empty_discovery_slot {
                    if trace_enabled() {
                        sink(ProviderEvent::Trace(format!(
                            "HID++ discovery address {} did not respond",
                            probe.device_index
                        )))?;
                    }
                } else {
                    outcome.errors.push(format!(
                        "{} via {} (slot {}): {error}",
                        probe.fallback_name,
                        probe.protocol.name(),
                        probe.device_index
                    ));
                }
            }
        }
        Ok(())
    }
}

impl SlotProbe<'_> {
    fn priority(&self) -> (bool, bool) {
        (
            !is_direct_only_hidpp(self.interface.vendor_id, self.interface.product_id),
            !self.was_known_slot,
        )
    }
}

struct SlotProbe<'a> {
    interface: &'a HidInterfaceInfo,
    protocol: &'a dyn BatteryProtocol,
    fallback_name: &'a str,
    key: &'a str,
    device_index: u8,
    was_known_slot: bool,
    mode: ScanMode,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_prioritizes_wired_then_persisted_slots_across_receivers() {
        let path =
            std::env::temp_dir().join(format!("volty-probes-{}.sqlite3", std::process::id()));
        {
            let mut state = DeviceState::open(&path).unwrap();
            state.record("second", 2).unwrap();
            state.record("second", 4).unwrap();
        }
        let mut provider = HidProvider::new(Some(DeviceState::open(&path).unwrap()));
        let receiver = HidInterfaceInfo {
            vendor_id: 0x046d,
            product_id: 0xc547,
            usage_page: Some(0xff00),
            usage: Some(2),
            interface_number: 2,
            release_number: 0,
            bus_type: "USB".into(),
            manufacturer_string: None,
            product_string: None,
            serial_number: None,
            path: CString::default(),
        };
        let wired = HidInterfaceInfo {
            product_id: 0xc095,
            ..receiver.clone()
        };
        let mut probes = Vec::new();
        for (key, interface) in [
            ("first", &receiver),
            ("second", &receiver),
            ("wired", &wired),
        ] {
            provider
                .plan_interface(
                    interface,
                    key,
                    ScanMode::Discover,
                    &mut |_| Ok(()),
                    &mut ProviderPoll::default(),
                    &mut probes,
                )
                .unwrap();
        }
        probes.sort_by_key(SlotProbe::priority);
        let order: Vec<_> = probes.iter().map(|p| (p.key, p.device_index)).collect();
        assert_eq!(
            &order[..3],
            &[("wired", 0xff), ("second", 4), ("second", 2)]
        );
        assert_eq!(order.len(), 15);
        drop(provider);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn device_ids_are_source_tagged_and_slot_specific() {
        let id = hid_device_id("046d:c547:2:ff00:0002:-", 1);
        assert_eq!(id.as_str(), "hid:046d:c547:2:ff00:0002:-#1");
        assert_ne!(id, hid_device_id("046d:c547:2:ff00:0002:-", 2));
        assert_ne!(id, DeviceId::new("bluetooth:046d:c547:2:ff00:0002:-#1"));
    }

    #[test]
    fn slot_qualifier_names_direct_connections() {
        assert_eq!(slot_qualifier(0xff), "direct");
        assert_eq!(slot_qualifier(3), "slot 3");
    }
}
