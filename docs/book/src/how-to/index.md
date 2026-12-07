# How-to guides

A how-to guide is where you look up one job when you know what you want to do; a [tutorial](../tutorials/index.md)
is a lesson you follow once, from start to end, to learn how EW works.

A guide gives short steps for one goal and no background. If you are new to EW, or new to its PLC, bus or pneumatic
pages, start with a tutorial.

## Available now

- [Install ElektraWatt](install.md): the Windows setup, silent installs, the Linux AppImage, the CLI archives and
  `EW_CONTENT_DIR`, upgrading and uninstalling.
- [Use the application window](application-window.md): the start page, new, sample and imported projects, recovery,
  the command palette, workspaces, the first-run setup and F1.
- [Start a project and use company standards](start-a-project.md): the New project dialog, what a company standard
  brings, making, changing and no longer using a company standard, and the check level.
- [Draw a page from the text interface](text-interface.md): reading a page as text, placing, autoconnect, frozen tags,
  terminal strips, external points, wires and junctions, delete and export, without a screen.
- [Use the command line on the sample project](headless-workflow.md): the `ew` program checks a project, writes its
  pages as PDF and SVG, exports the cable list and the bill of materials, queries it in SQL, and writes the wire list,
  the workshop's lists, the label files, the drawings for drilling and the package. You need a checkout of the
  repository and the `ew` program.
- [Define a supply potential](define-supply-potential.md): a potential's name, type and voltage from a selected wire,
  junction or terminal.
- [Choose parts](choose-parts.md): a device's part from the property grid or the part selection, a device placed
  from its part, and where the parts are listed.
- [Add an auxiliary block to a device](add-auxiliary-block.md): Add part… on a device, the join of a placed contact,
  Add to a device… in Parts, the names the block's pins take, and taking a block off.
- [Draw a panel layout](panel-layout.md): a panel layout page, its enclosure and mounting plate, rails and ducts,
  and the devices placed on them.
- [Place devices in the door, and make holes and cable glands](cabinet-surfaces.md): the door and the other surfaces
  of a cabinet, the holes and cut-outs a part brings and those you add, the checks of a hole, the cable glands and
  the hole table.
- [Route the cabinet's wires and give them their lengths](route-wires.md): Route on the cabinet's page and its card,
  a wire's way and length, the duct fill, the reserve and the door loop, a wire made on site, a length typed by hand,
  and a way that no longer holds.
- [Print the workshop's lists](workshop-lists.md): the wire list and its columns, the assembly lists, the cut list,
  the consumables and the workshop stock they read, the rework list after a release, printing and handing them over.
- [Export the labels, the drilling drawings and the package](workshop-package.md): the label files for your label
  program, the templates and DXF files for drilling, and the package for the workshop with what is in it.
- [Work in the PLC workspace](plc-workspace.md): what a station, a rack, a slot, a channel and a symbol are, the
  jobs of TIA Portal and where they are here, making and changing a station, addresses, the PLC grid, bus pages and
  their nets, and the exchange with PLC software.
- [Make your own parts](own-parts.md): a terminal, a cable, a cabinet, a card, a head station such as an IM 152, a
  switch such as a SCALANCE or a device on PROFINET, typed from its data sheet in Parts and kept in My parts.
- [Work in the Fluid workspace](fluid-workspace.md): a circuit on a fluid page, its medium, a valve's solenoid on an
  electrical page, the two kinds of valve terminal, and the tubes and the tube list.
- [Upgrade a project](upgrade-a-project.md): what a release reads and writes, opening a project of an older format,
  the backup of the first save, `ew upgrade`, and what changes in the format from 0.1.0.

More follow the [command-line how-to](headless-workflow.md), for example replaying a
command log with `ew apply`, checking a project in a CI job, and exporting for a single page range.

## Writing a how-to guide

A guide names its goal in the title ("Export one page range as SVG"), lists what you need, gives numbered steps and
ends when the goal is met. Facts that belong to a command or a rule go to the [reference](../reference/index.md), and
are linked, not repeated.
