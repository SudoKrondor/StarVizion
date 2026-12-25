//! The devices the user has had, with the names and the icon given to them, in and out of the
//! database (D43, D64).

use rusqlite::types::ValueRef;
use rusqlite::{Connection, Transaction};

use super::read::one;
use super::words::Word;
use super::{RowError, word};
use crate::{DeviceIdentity, DeviceNaming, SignalNaming};

/// Every device the user has had, and a line for each that could not be read.
pub(super) fn read(
    connection: &Connection,
) -> Result<(Vec<DeviceNaming>, Vec<String>), rusqlite::Error> {
    let mut ids = connection.prepare("SELECT id, name FROM devices ORDER BY id")?;
    let ids: Vec<(i64, String)> = ids
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut devices = Vec::new();
    let mut problems = Vec::new();
    for (id, name) in ids {
        match read_one(connection, id, &name) {
            Ok(device) => devices.push(device),
            Err(RowError::Sql(error)) => return Err(error),
            Err(RowError::Invalid(why)) => {
                problems.push(format!(
                    "the names of the device \"{name}\" were not read: {why}"
                ));
            }
        }
    }
    Ok((devices, problems))
}

fn read_one(connection: &Connection, id: i64, name: &str) -> Result<DeviceNaming, RowError> {
    let query =
        "SELECT vendor_id, product_id, serial, path, model, icon FROM devices WHERE id = ?1";
    let (device, model, icon) = one(connection, query, [id], |row| {
        let serial: Option<String> = row.get(2)?;
        let path: String = row.get(3)?;
        let device = DeviceIdentity::new(row.get(0)?, row.get(1)?, serial.as_deref(), &path);
        let icon = match row.get_ref(5)? {
            ValueRef::Null => None,
            _ => Some(word(row, 5)?),
        };
        Ok((device, row.get(4)?, icon))
    })?;
    let mut signals = connection.prepare_cached(
        "SELECT kind, number, name FROM signal_names WHERE device_id = ?1 ORDER BY kind, number",
    )?;
    let mut rows = signals.query([id])?;
    let mut signals = Vec::new();
    while let Some(row) = rows.next()? {
        signals.push(SignalNaming {
            kind: word(row, 0)?,
            number: row.get(1)?,
            name: row.get(2)?,
        });
    }
    Ok(DeviceNaming {
        device,
        model,
        icon,
        name: name.to_owned(),
        signals,
    })
}

/// Puts `devices` in place of all there are. Names are saved trimmed, and a Signal's blank one not
/// at all.
pub(super) fn write(
    transaction: &Transaction<'_>,
    devices: &[DeviceNaming],
) -> Result<(), rusqlite::Error> {
    transaction.execute("DELETE FROM devices", [])?;
    for DeviceNaming {
        device,
        model,
        icon,
        name,
        signals,
    } in devices
    {
        let named = signals
            .iter()
            .filter(|signal| !signal.name.trim().is_empty());
        transaction.execute(
            "INSERT INTO devices (vendor_id, product_id, serial, path, name, model, icon) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            (
                device.vendor_id(),
                device.product_id(),
                device.serial(),
                device.path(),
                name.trim(),
                model,
                icon.map(|icon| icon.word()),
            ),
        )?;
        let id = transaction.last_insert_rowid();
        for signal in named {
            transaction.execute(
                "INSERT INTO signal_names (device_id, kind, number, name) VALUES (?1, ?2, ?3, ?4)",
                (id, signal.kind.word(), signal.number, signal.name.trim()),
            )?;
        }
    }
    Ok(())
}
