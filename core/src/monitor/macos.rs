//! macOS, through the ddc-macos crate. Type-checked against its interface, never run on a Mac.
use super::protocol::{edid_id, edid_name};
use super::{Fault, Feature, Info, Screen, Screens};
use crate::Result;
use ddc::Ddc;
use ddc_macos::{Error, Monitor};

pub struct SystemScreens;

struct Panel(Monitor);

impl Screens for SystemScreens {
    fn list(&self) -> Result<Vec<Box<dyn Screen>>> {
        let all = Monitor::enumerate().map_err(|e| e.to_string())?;
        Ok(all.into_iter().map(|m| Box::new(Panel(m)) as Box<dyn Screen>).collect())
    }
}

fn fault(error: Error) -> Fault {
    match error {
        Error::Ddc(ddc::ErrorCode::Invalid(_)) => Fault::Unsupported,
        e => Fault::Failed(e.to_string()),
    }
}

impl Screen for Panel {
    fn info(&self) -> Info {
        let edid = self.0.edid().unwrap_or_default();
        let screen = self.0.handle();
        let id = edid_id(&edid).unwrap_or_else(|| format!("{:04X}{:04X}", screen.vendor_number(), screen.model_number()));
        Info {
            maker: super::protocol::brand(&id).into(),
            key: format!("{id}-{}", screen.unit_number()),
            name: self.0.product_name().or_else(|| edid_name(&edid)).unwrap_or(id),
            connection: String::new(),
            hdr: false,
            hdr_ready: false,
            built_in: false,
            in_use: true,
            area: None,
        }
    }

    fn capabilities(&mut self) -> std::result::Result<String, Fault> {
        self.0.capabilities_string().map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(fault)
    }

    fn get(&mut self, feature: Feature) -> std::result::Result<(u16, u16), Fault> {
        self.0.get_vcp_feature(feature.code()).map(|v| (v.value(), v.maximum())).map_err(fault)
    }

    fn set(&mut self, feature: Feature, value: u16) -> std::result::Result<(), Fault> {
        self.0.set_vcp_feature(feature.code(), value).map_err(fault)
    }
}
