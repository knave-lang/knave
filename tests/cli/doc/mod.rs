mod color;
mod diagnostic_codes;
mod hidden_kernel_form;
mod module;
mod output;
mod search;
mod term;
mod types;
mod write_code;
mod write_compiler_pages;
mod write_folder;
mod write_links;
mod write_types;

const GEOMETRY: &str = "(export area)\n\n(defn area (width height) \"Multiplies a width by a height.\" (* width height))\n";
const GEOMETRY_ENTRY: &str = "(use geometry area)\n\n(defn main () (println (area 3 4)))\n";
const TRUE_PAGE: &str = "true\n\nIs the [bool] value true.\n\nIt is a kernel constant, so macro code and program code see the same\nbooleans.\n\n(if true 1 2)\n=> 1\n";
