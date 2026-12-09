// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shell's three levels as views of one [`ShellModel`] (ADR-0035 amendment 5): the [`Whole`], what runs actions
//! and reaches the areas, and an area's lens [`Area`], the shell seen as one area's. `ShellModel` derefs to `Whole`,
//! `Whole` to the [`Frame`], `Area<S>` to `Whole`; nothing derefs to `ShellModel`, so no area reaches it. A view is
//! the very `ShellModel` it was made from, cast by `ref-cast` (`#[repr(transparent)]`), so it costs nothing and
//! changes no order of effects.

use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};

use ref_cast::RefCast;

use super::{Frame, ShellModel, cabinet, fluid, outputs, pages, parts, plc, properties, schematic, start};

/// The shell as the whole sees it: the [`Frame`] (by `Deref`), and what runs actions and reaches the areas.
#[derive(RefCast)]
#[repr(transparent)]
pub struct Whole {
    shell: ShellModel,
}

/// The shell seen as area `S`'s: its own state, and the [`Whole`] by `Deref`.
#[derive(RefCast)]
#[repr(transparent)]
#[expect(
    dead_code,
    reason = "no area is converted yet: plc's package (WP-19) makes the first lens"
)]
pub(crate) struct Area<S> {
    shell: ShellModel,
    state: PhantomData<S>,
}

/// The state of one area, found among the [`Areas`] by its type.
#[expect(
    dead_code,
    reason = "no area is converted yet: plc's package (WP-19) reads the first state"
)]
pub(crate) trait AreaState {
    /// The area's state among `areas`.
    fn of(areas: &Areas) -> &Self;
    /// The area's state among `areas`, to change.
    fn of_mut(areas: &mut Areas) -> &mut Self;
}

/// `Areas`, one field per area named by its folder, and each area's [`AreaState`].
macro_rules! areas {
    ($($area:ident),* $(,)?) => {
        /// The state of each area, its own (`shell/<area>/state.rs`).
        #[derive(Default)]
        #[expect(dead_code, reason = "fluid's state is empty: no field of it is read until fluid's package")]
        pub(crate) struct Areas {
            $(
                #[doc = concat!("The ", stringify!($area), " area's state.")]
                pub(in crate::shell) $area: $area::State,
            )*
        }

        $(
            impl AreaState for $area::State {
                fn of(areas: &Areas) -> &Self {
                    &areas.$area
                }
                fn of_mut(areas: &mut Areas) -> &mut Self {
                    &mut areas.$area
                }
            }
        )*
    };
}

areas!(
    schematic, parts, pages, start, properties, cabinet, plc, outputs, fluid
);

impl Deref for ShellModel {
    type Target = Whole;
    fn deref(&self) -> &Whole {
        Whole::ref_cast(self)
    }
}

impl DerefMut for ShellModel {
    fn deref_mut(&mut self) -> &mut Whole {
        Whole::ref_cast_mut(self)
    }
}

impl Deref for Whole {
    type Target = Frame;
    fn deref(&self) -> &Frame {
        &self.shell.frame
    }
}

impl DerefMut for Whole {
    fn deref_mut(&mut self) -> &mut Frame {
        &mut self.shell.frame
    }
}

impl<S> Deref for Area<S> {
    type Target = Whole;
    fn deref(&self) -> &Whole {
        Whole::ref_cast(&self.shell)
    }
}

impl<S> DerefMut for Area<S> {
    fn deref_mut(&mut self) -> &mut Whole {
        Whole::ref_cast_mut(&mut self.shell)
    }
}
