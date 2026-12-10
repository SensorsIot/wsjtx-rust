package WstxModelBindings {
    private import ScalarValues::*;

    doc /* Shared metadata for the product model: how far an element is built, and the code
         that implements it. */

    enum def ImplementationStatus {
        doc /* How far an element is built. */
        enum target { doc /* Planned, not built. */ }
        enum partial { doc /* Partly built. */ }
        enum implemented { doc /* Built. */ }
    }
    metadata def BuildStatus {
        doc /* The status of the element it marks. */
        attribute build : ImplementationStatus;
    }
    metadata def ImplementedIn {
        doc /* The modules of the code that implement the element it marks, separated by
             semicolons. */
        attribute module : String;
    }
}
