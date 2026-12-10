package WstxModelNotes {
    private import ScalarValues::*;

    doc /* Shared metadata for the product model: what the model leaves unsaid, and where a
         rule comes from. */

    metadata def NotStated {
        doc /* Something observable that the code needs and the model lacks. Needs a
             decision. The text says what is open and what applies meanwhile. */
        attribute what : String;
    }
    metadata def Conflict {
        doc /* Two statements that disagree: in the model, or between the model, the code
             and a named reference. The text names both. */
        attribute what : String;
    }
    metadata def LeftOpen {
        doc /* A choice left to the code on purpose, with the limit it must respect. */
        attribute what : String;
    }
    metadata def CoderChoice {
        doc /* A promise the coder chose where neither the model nor the ProductOntology
             decided it, with the user in mind. The principal may overrule it. */
        attribute what : String;
    }
    metadata def FollowsSource {
        doc /* The external reference a rule follows, with its version. */
        attribute reference : String;
    }
    metadata def Debugging {
        doc /* A clause of a debugging function: it serves finding faults, not
             operating. */
    }
    metadata def DiffersFromSource {
        doc /* A deliberate difference from the reference a rule follows. The text says what
             the reference does, what the product does, and the requirement of the product
             that needs the difference. */
        attribute what : String;
    }
    metadata def DesignGoal {
        doc /* How well the product does its work, against a reference or within a budget:
             no process; it has its measure and its case, and nothing requires or assumes
             it. */
    }
}
