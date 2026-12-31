//! Unstitch saves the persistent names of the faces it takes out in the feature's `face_names`, as
//! other features with face picks do (#45349). Each face is found again by its name, on the
//! feature's body, when a change before the feature moves it.
//! A design saved before has no such names: each face is the one nearest the saved point, as
//! before, until it is picked again. It needs no rewriting, as a JSON step has no model to name the
//! faces in. The last release warns about the newer format number, takes the faces nearest the
//! points, and keeps the names when it saves.
