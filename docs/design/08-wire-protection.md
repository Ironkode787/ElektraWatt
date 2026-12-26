# Connections, terminals and cables: what protects a wire

A chapter of [Connections, terminals and cables](08-connections-terminals-cables.md), whose table says where each section lives.
It belongs to [§4.2](08-connectivity-wires.md#42-profile-rules), which sizes a wire by what protects it.

---

## 4.2.1 What protects a wire

**A wire is protected by the protective device directly before it; else by the largest feeder that is known behind the
boxes it hangs on; else by what its supply states of itself.** One function answers it. The sizes, Properties, the
lists, the notice and the check ask it, and none of them reads the flow for it.

**The one function:** `ew_derive::protected(q, potential) -> Protected`

```rust
struct Protected {
    by: Option<Protector>,          // what protects it, its rating stated or not
    rating: Option<Protection>,     // the largest rating that is known: what the size reads
    supplies: Vec<(Supply, Option<Dec3>)>, // those that reach it before any protective device, with what each states
    unrated: Vec<Id<Device>>,       // the protective devices it stands behind that state no rated current
}
enum Protector { Device(Id<Device>), Supply(Supply) }
enum Supply { Project, Mark(Id<Function>), Device(Id<Device>) }
```

A supply that states nothing is *open*. A box with a known and an open feeder has a rating and an open supply.

1. *A protective device before it*, with no box between: that device alone, as the flow's `protected_by` says it. One
   that states no rated current is still what protects the wire (`by`), without a rating: nothing looks further
   upstream for another.
2. *A box* is a device whose inside is not known: a function that passes nothing through, gives nothing and protects
   nothing (a filter, a drive). A wire on it that no supply reaches by itself takes the largest rating among **all** its
   feeders, at any depth, through two boxes too. A feeder whose rating is not known neither raises nor lowers it. The
   size of the class is left only where no feeder's rating is known; `by` is then the first device among them.
   - The flow gathers the feeders (`FlowEntry::feeders`) until a pass adds none, not at the first that arrives. A box
     and a contact pass on all they get.
   - A potential reached first over a protective device stands behind it: it keeps that device as its one feeder,
     passes that on, and gives nothing back over the device. So the 2 A control wire of a drive stays a 2 A wire
     beside the drive's 25 A.
   - As before, a return, an earth, a wire whose pin carries Signal, a bus and an analogue value have no feeder.
3. *Before the first protective device* the wire has what its supplies state, the largest where there are several.
4. *A return* (N, M, L−) has the `rating` of its own protective device or none. Its wires then take the largest feeder
   they return (`ReturnRating`), else the largest its supplies state. An earth has no answer here.

**A supply is a root of the flow, and each states its own protection in one place:**

| Supply | What it is | Where a person states its protection |
|---|---|---|
| `Project` | the infeeds from where the project's supply comes from that carry its current, AC or DC | Project properties, Supply, **Upstream rating** |
| `Mark` | any other infeed (a UPS, a control voltage from elsewhere) | a protective device drawn behind it; the wires up to that device stay open |
| `Device` | a device with a pin that gives a voltage: a power supply, a battery, a transformer's secondary | its **Output current** (A), in Parts under Technical data, or in the device's Properties for that device alone |

- *Output current* is the technical value `output_current`, which the format, the starter parts and the text files
  have. It becomes a declared field, offered on every electrical part with a pin that gives a voltage, so also on a
  part a person makes; its reader is the wire sizing, as of Rated current. It is one value for the device and holds
  for each of its outputs. No format change.
- An output of a PLC card is no supply here, by the predicate `unfed_devices` has: its wires are not named.

**The project's supply is what is drawn** (`project_supply()`):

- *Its place* is, as now, the origin the project states, else that of the first infeed drawn that names one.
- *Its current* is the one the project states where an infeed from that place carries it, or where none carries a known
  one; else that of the first infeed drawn from that place. A stated 230 V AC therefore never shuts out the only supply
  drawn, 24 V DC.
- *The first value typed* in a project without supply settings (`project.settings.set`) starts from the drawing
  (`drawn_supply`): the highest voltage the infeeds from that place carry, frequency 0 for DC and 50 Hz for AC, three
  phases where L1, L2 and L3 are drawn, else one, N and PE as drawn. Where no infeed is drawn it starts from the first
  device drawn that gives a voltage and has no input (a battery); where none is drawn, as now: one phase, N, PE, 230 V,
  50 Hz.

**An open supply is said once, by EW-POT-025.** One finding per supply names every wire of a mains or control circuit
that it reaches before a protective device, also behind a box that has a known feeder beside it. Its words name the
place of the table above, and its fix opens that place: Project properties, or the device's Properties; for a device
without a part, the choice of a part. For a mark it has no fix. The lists print the size such a wire has and flag
nothing in the row.

**A protective device without a rated current gets the same word.** EW-POT-025 names it too, one finding per device, with
every wire of a mains or control circuit behind it, also behind a box that has a known feeder beside it: "-F1 has no
rated current: wires 3 and 4 behind it are not sized by it." It asks for the Rated current at the device's part in Parts;
its fix opens that row in the device's Properties, or the choice of a part for a device without one. Protected by in
Properties says "-F1, no rated current".

| Place that asks or answers today | Becomes |
|---|---|
| `protection`, `protector`, `supply_protection`, `unprotected_from`, `OpenInfeed` | gone: members of `Protected` |
| `open_infeeds` (marks alone), `of_project_supply` | its private steps: to the root, with the devices that give there; from a mark to `Project` or `Mark` |
| `feeders` in the flow (stops at the first arrival) | gathers until nothing is added (rule 2) |
| `ProjectSupply::run` (DC only by the project's settings) | the current by the drawing, as above |
| `project.settings.set` (230 V 50 Hz AC written in) | starts from `drawn_supply` |
| `rating` in `wire_props` | `rating`; for a return then `ReturnRating`, then the largest of `supplies` |
| `feeder_rating` (of `ReturnRating`), `EndRating` and the PE ends in `rating` | `rating`; no return is asked what it returns |
| `wire_rating`, `required_rating` (EW-POT-022, EW-POT-024) | unchanged: they ask that `rating` |
| `unrated` (reads the distance and `protected_by`) | "no supply" where `by` is none and the potential has neither a supply nor a feeder; "no protection" where only open supplies reach it, also behind a box |
| `unfed_protection` (reads the distance) | the breaker is unfed only where its potential has no feeder either |
| `raised_ratings` | walks the wires where `by` is none and a supply is open |
| Protected by in Properties, `prop_via` and its link | `by`; a supply that is a device links to its Parts row, as a breaker does |
| `protected_by_device_id`, `protected_by_cp` in the SQL views | both from `by`: a protective device and, where it stands directly before the potential, its pin; empty for a supply |
| EW-POT-025 | the open ones of `supplies`, with a third form for a device; and `unrated`, with words of their own |

| What a person does | The window says |
|---|---|
| Wires a mains filter behind a 25 A breaker to a drive that also has a 24 V control feeder of 2 A | the wires between filter and drive and those to the motor are 6 mm², through -F1, rated 25 A; the control wire keeps 0.75 mm² |
| Gives a box one feeder without protection and one behind 10 A | the wires behind it carry 10 A; EW-POT-025 names them with the wires before the box, once, under the supply that is open |
| Draws only a 24 V DC supply and types 63 A as Upstream rating | the settings hold 24 V DC; the wires to the first breaker become 25 mm² and the finding goes |
| Draws a battery of his own before a 63 A breaker | EW-POT-025: the wires from -G1 answer to no rating, type its Output current. With 63 A typed they become 25 mm² |
| Draws a power supply whose part states 5 A | nothing; Protected by says the supply -G2, 5 A, and the wires keep 0.75 mm² |
| Draws a breaker of his own whose part states no rated current | EW-POT-025: -F1 has no rated current, type it in Parts; Protected by says "-F1, no rated current". With 63 A typed the wires behind it become 25 mm² |
| Draws a second supply on a page of its own | a finding of its own, which asks for a protective device; the Upstream rating does not answer it |

**An older project** is not rewritten on opening. Derived sizes follow the rule at once: wires behind a box can become
thicker, and so can wires from a power supply that states more than they carry; a size set by hand and a cable keep
theirs and are held against the rating (EW-POT-022, EW-POT-024). A DC project whose settings were written as 230 V AC
has its Upstream rating counted; its title block prints the settings until a person corrects them. EW-POT-025 can be
new for a supply, for a device that gives a voltage without a stated Output current, and for a protective device without
a rated current.

**Left out:** a column or a mark in the lists; an output current for each pin; the sum of feeders; selectivity. A control
output of a box, drawn as neither Signal nor a pin that gives, takes the largest feeder too: thicker than it needs, never
thinner.
