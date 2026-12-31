# 3D home

*[Version française](3d-home.fr.md)*

The **3D home** page shows your home and the state of your devices, room by room. The plan is made in a
browser, with an administrator account; the mobile app then shows it.

The page is hidden at first: turn it on in **Settings › Home › Menu**.

## Contents

- [Three ways to make the plan](#three-ways-to-make-the-plan)
- [What a 3D model needs](#what-a-3d-model-needs)
- [Prepare the model](#prepare-the-model)
- [Export the file](#export-the-file)
- [Import and check](#import-and-check)
- [Common problems](#common-problems)

## Three ways to make the plan

- **Draw it** in Breezone, freehand or over an image or a PDF of your plan.
- **Ask Claude or ChatGPT**, from a photo of each floor.
- **Import a 3D model** made with SketchUp, Blender, Sweet Home 3D or other software. The rest of this page
  explains how to prepare it.

## What a 3D model needs

Breezone mostly relies on two things: **the names of the groups** and **the shape of the walls**.

1. One group per floor and per kind of object, at the top level of the file, with a clear name.
2. All the floors at their real height, in the same file, with the ground of the ground floor at 0.
3. Walls that touch each other, with a thickness, and a piece of wall over each door.
4. The roofs, the ceilings, the furniture and the outdoors in groups of their own.
5. One ground or one ceiling per room, that bears the name of the room.
6. An export as **KMZ** (SketchUp) or **GLB** (other software).

None of this is mandatory: a file without groups is cut by its heights. But the tidier the file, the less
there is to correct.

## Prepare the model

### Groups

A tidy file looks like this:

```text
Ground floor walls
Ground floor grounds
Ground floor openings
Ground floor ceilings
Ground floor furniture
Floor 1 walls
Floor 1 grounds
Floor 1 openings
Floor 1 ceilings
Floor 1 furniture
Roof
Terrain
Garden
```

The name of each group tells what it holds. Capitals and accents do not matter, and French and Spanish names
are understood too.

| Content | Words recognised in the name |
| --- | --- |
| Floor | `Ground floor`, `Floor 1`, `1st floor`, `Level 1`, `Basement`, `Attic`, `Mezzanine` |
| Roof | `Roof` |
| Ceilings | `Ceiling` |
| Furniture | `Furniture`, `Deco` |
| Outdoor | `Terrain`, `Outdoor`, `Garden`, `Yard`, `Fence`, `Hedge`, `Trees`, `Pool`, `Carport`, `Neighbour` |
| Ignored | `People`, `Figure` |

- **The groups of one floor must name the same floor**: "Ground floor walls" and "Ground floor openings" make
  one floor.
- **When a name holds several of these words**, the outdoors come first, then the ceilings, the furniture, the
  roofs and last the floors. So "Ground floor furniture" is furniture, but "Ground floor garden walls" goes
  outdoors: avoid such names.
- **Name every group**: once a floor is recognised, a group with an unknown name is taken for furniture.
- **No more than 40 groups at the top level**. Over that, the names are not read and the file is cut by its
  heights.

### Floors

- Put all the floors in the same file, one over the other, at their real height. The ground floor is the one
  whose ground is nearest to the height 0.
- Each floor needs a flat ground.
- You can also import a single floor per file.

### Walls

- **Close the rooms**: the walls must touch at the corners. A gap joins two rooms.
- **Carry the wall over the doors**. The rooms are looked for 2.25 m over the ground: an opening that goes up
  to the ceiling joins both rooms, unless it is a narrow passage (1.25 m at most) between two ends of walls.
- **Give the walls a thickness**, as in real life. When a floor is seen alone, the partitions are cut and
  their thickness shows. The outer walls at the back stay whole; those in front of the rooms only show through,
  and the tall furniture goes down with them.
- **Close the outline of the home**: an outer wall is known by what it separates, a room and the outside.
  Otherwise, it is cut like a partition.
- **Do not put the roofs or the ceilings with the walls**: they would hide the inside.

### Names of the rooms

In the group of the grounds or of the ceilings, make one object per room and give it its name: "Living room",
"Main bedroom", "Ceiling kitchen". The room takes this name in Breezone.

- A ground that names a room must be flat (less than 10 cm thick) and at the height of the ground of the floor.
- A ground shared by several rooms can only name one of them properly.
- A room without a name is called "Room 2", "Room 3"…: you rename it afterwards.

### Windows

- Use a **transparent** material for the glass: this is how the windows are recognised. In a file without glass,
  the holes in the outer walls are used.
- Windows and doors go with their floor, for example in "Ground floor openings".

### Furniture

Make one group per piece of furniture, with its name, in the "Furniture" group of the floor. Each one can then be
moved, turned, copied or deleted in Breezone, and linked to a device. Pieces that touch, without a group, are put
together as one. Over 300 pieces on a floor, the smallest ones stay fixed.

### Outdoors

The land, the garden, the fences and the house next door are shown around the whole home and in the "Land" view, not
when a single floor is shown. The land takes the size of what the file holds. Only the objects that have a name and
are smaller than 5 m can be moved.

### Scale

Draw at the real size. Metres, centimetres, millimetres, inches and feet are guessed, and the width can be corrected
during the import. Walls that are not along the axes are straightened.

## Export the file

| Software | Advised format |
| --- | --- |
| SketchUp | **KMZ** (File › Export › 3D Model) |
| Blender and most of the others | **GLB** |
| Sweet Home 3D | **OBJ**, in a ZIP with its MTL file and its textures |

DAE, FBX, 3DS, USDZ, 3MF and STL are read too. STL has neither names nor colours: keep it for when you have nothing
else. A `.skp` file cannot be read directly.

- **Textures** must be in the file. KMZ and GLB hold them; for the other formats, put everything in a ZIP.
- **Size**: at most 300 MB for the file, and 60 MB per floor once converted. Reduce large textures and very detailed
  plants if needed.
- Before the export, delete what is not needed: people, dimensions, hidden objects.

The file is read in your browser. Only the converted floors are sent, to your Breezone server and nowhere else.

## Import and check

1. Open **3D home**, then drop the file. If the home already exists: **Edit › Import**.
2. Look at the **floors found**. If they are wrong, try "By height" instead of "By groups".
3. Show **each floor**: you must see the inside, without a roof or a ceiling.
4. Check the **groups of the file**: the list on the right of each name changes its kind.
5. Check the **width**, the **depth** and the **orientation**.
6. Go through the **rooms found**, then choose **Import** and **Save**.

After that, **Edit** lets you rename the rooms, move or erase walls, detect the windows and place your devices.

Importing a file again replaces the floors you chose:

- The modules placed on the plan and the furniture added by hand stay where they are.
- A module linked to a piece of furniture of the file follows it, as long as it keeps its name and its size. So name the
  objects you link.
- The walls changed and the openings added in Breezone are to be done again.
- The **Modules to place again** list shows, before the import, those whose furniture is gone or that are out of the
  home. If everything is shifted, correct **To the right** and **To the front**.

For the mobile app, open the 3D home page once in a browser with
an administrator account: it prepares the preview.

## Common problems

| What you see | What to do |
| --- | --- |
| A roof or a ceiling hides a floor | Give the group the kind "Roof" or "Ceilings". If it is mixed with the walls, separate it in your software. |
| A house next door or a garden in a floor | Give the group the kind "Outdoor". |
| Walls or partitions are missing | Check that their group is a floor, not "Furniture". |
| Too many floors, or not enough | Match the groups with the right floor in the list, or try "By height". |
| Two rooms are only one | Close the walls and add the piece of wall over the door, or split the room in **Edit › Rooms**. |
| A room has no name, or a wrong one | Rename it in Breezone, or name its ground or its ceiling in the file. |
| The home lies on its side | **Stand a lying model up** button. |
| The home is too large or too small | Correct the width: the rest follows. |
| White surfaces, or without a texture | Export with the textures, as KMZ, GLB or in a ZIP. |
| "The file is too large" | Reduce the textures, remove very detailed objects, or import one floor per file. |
