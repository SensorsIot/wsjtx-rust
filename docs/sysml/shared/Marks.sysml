package WstxMarks {
    doc /* The marks the factory reads on the elements of the model. */
    private import ScalarValues::*;

    enum def BuildProgress {
        doc /* How far an element is built. */
        enum planned {
            doc /* Planned, not built. */
        }
        enum partlyBuilt {
            doc /* Partly built. */
        }
        enum built {
            doc /* Built. */
        }
    }

    metadata def BuildStatus {
        doc /* The mark of how far the element it marks is built. It never says that a test ran;
               what is planned is not shown as built. */
        attribute build : BuildProgress {
            doc /* The BuildProgress of the marked element. */
        }
    }

    metadata def ImplementedIn {
        doc /* The mark of the code that builds the element it marks. */
        attribute module : String {
            doc /* The modules of the code, separated by semicolons. */
        }
    }

    metadata def CaseLevel {
        doc /* The mark of how large the piece of the product is that a test case tests, from 1 to
               4: the test runs at the cheapest level that can show its result. */
        attribute level : Integer {
            doc /* The level, from 1 to 4. */
        }
    }

    metadata def ForRegressionTests {
        doc /* The mark of a VerificationCase that holds whole courses of the assembled program,
               which show what the product must never lose: each of its courses is a
               RegressionTest. A VerificationCase without it proves no less; it is only not chosen
               for that. */
    }

    metadata def FollowsSource {
        doc /* The mark of the outside reference a rule follows, with its version, such as WSJT-X.
               */
        attribute reference : String {
            doc /* The reference and where in it. */
        }
    }

    metadata def DiffersFromSource {
        doc /* The mark of a difference from the reference a rule follows, which the principal
               decided: what the reference does, what the product does, and the requirement that
               needs the difference. */
        attribute what : String {
            doc /* The text of the mark. */
        }
    }

    metadata def NotStated {
        doc /* The mark of something the code needs that the model lacks: what is open and what
               applies meanwhile. It needs a decision. */
        attribute what : String;
    }

    metadata def Conflict {
        doc /* The mark of two statements that disagree, naming both. */
        attribute what : String;
    }

    metadata def LeftOpen {
        doc /* The mark of a choice left to the code on purpose, with the limit it must respect. */
        attribute what : String;
    }

    metadata def CoderChoice {
        doc /* The mark of a choice the coder made where the model did not decide it. The principal
               may overrule it. */
        attribute what : String;
    }

    metadata def Debugging {
        doc /* The mark of what serves finding faults, not operating. */
    }

    metadata def DesignGoal {
        doc /* The mark of how well the product does its work, against a reference or within a
               budget: it has its measure and its case, and nothing but a need requires it. */
    }
}
