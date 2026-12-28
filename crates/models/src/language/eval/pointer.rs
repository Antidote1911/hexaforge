use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;

impl Engine<'_, '_> {
    fn pointer_base(&mut self, name: &str, raw: i128, parent: &str, at: Place) -> Result<i128> {
        let function = self.program.functions.get(name).ok_or_else(|| {
            Error::new(at.line, say!("Fonction pointer_base inconnue · {name}" => "Unknown pointer_base function · {name}"))
        })?;
        if function.args.len() != 1 || function.args[0].variadic {
            return Err(Error::new(
                at.line,
                tr("pointer_base attend une fonction à un argument"),
            ));
        }
        let number = Value::Number(raw.unsigned_abs() as u64);
        let value = if raw < 0 {
            Value::Unary("-".into(), Box::new(number))
        } else {
            number
        };
        match self.invoke(name, function, &[value], parent, at)? {
            Exit::Return(Some(base)) => Ok(base),
            _ => Err(Error::new(
                at.line,
                tr("Base du pointeur non renvoyée par la fonction"),
            )),
        }
    }

    pub(super) fn pointer(
        &mut self,
        d: &Declaration,
        pointer: &Pointer,
        name: &str,
        parent: &str,
        at: Place,
    ) -> Result<(Field, u64)> {
        let ty = self.resolve(&pointer.ty, at.line)?;
        let Some(Scalar::Num(kind @ (Kind::Int(_) | Kind::Uint(_)))) =
            scalar(ty, Language::Pattern)
        else {
            return Err(Error::new(
                at.line,
                tr("Adresse entière attendue sur 8 à 64 bits"),
            ));
        };
        let address = Place {
            big: pointer.big.unwrap_or(at.big),
            ..at
        };
        let mut slot = self.new_field(
            name,
            &format!("{} * : {}", d.ty, pointer.ty),
            parent,
            address,
        )?;
        // The variable name denotes the target in expressions. The address itself
        // has a distinct path for selection, annotations and detailed exports.
        slot.path.push_str(".$adresse");
        let raw = self.number(&mut slot, kind, address)?;
        let base = match &d.attrs.pointer_base {
            Some(callback) => self.pointer_base(callback, raw, parent, at)?,
            None => 0,
        };
        let pos = base
            .checked_add(raw)
            .and_then(|v| u64::try_from(v).ok())
            .and_then(|offset| at.lower.checked_add(offset))
            .filter(|&p| p <= at.upper)
            .ok_or_else(|| {
                Error::data(
                    at.line,
                    say!("Cible du pointeur « {name} » hors de la plage" => "Target of pointer “{name}” out of range"),
                )
            })?;
        let target = Place {
            pos,
            depth: at.depth + 1,
            ..at
        };
        let (mut child, _) = self.contents(d, name, parent, target, &mut None)?;
        self.bits.reset_shift();
        self.remember(&child)?;
        child.name = format!("*{name}");
        slot.kind = None;
        slot.read_only = true;
        slot.pointer_target = Some(pos);
        slot.value = format!("{raw} → 0x{:X}", pos - at.lower);
        slot.children.push(child);
        self.present(&mut slot, &d.attrs, address)?;
        let end = slot.range.end;
        Ok((slot, end))
    }
}
