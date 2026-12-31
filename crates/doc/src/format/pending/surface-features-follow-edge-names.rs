//! A Ruled Surface, a Blend Surface and a Surface Loft with a section on a body's edges save, for each
//! edge picked on a body, its name (`edge_names`) and where it was (`edge_refs`), as a Boundary Surface
//! does, and find the edge by its name when a change before them moves it (#45352). A loft's are section
//! by section, a blend's from its first side to its second.
//! A pick whose edge is gone refuses the feature. An older design has only the points, builds as it did,
//! and gets a name for an edge picked anew. The last release opens a design that has them with a
//! newer-format warning, reads the points alone and keeps the names when saving.
