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
        doc /* How much of the element is built. This mark gives no test result. */
        attribute build : BuildProgress {
            doc /* The BuildProgress of the marked element. */
        }
    }

    metadata def ImplementedIn {
        doc /* The code modules that implement the marked element. */
        attribute module : String {
            doc /* The modules of the code, separated by semicolons. */
        }
    }

    metadata def ForRegressionTests {
        doc /* A VerificationCase selected for regression testing of the assembled program. */
    }

    metadata def FollowsSource {
        doc /* The outside reference and version a rule follows. */
        attribute reference : String {
            doc /* The reference and where in it. */
        }
    }

    metadata def DiffersFromSource {
        doc /* A departure approved by the principal, naming the reference behaviour, the
               shack's behaviour and the requirement that calls for it. */
        attribute what : String {
            doc /* The text of the mark. */
        }
    }

    metadata def NotStated {
        doc /* A missing rule awaiting a decision, with the interim choice. */
        attribute what : String;
    }

    metadata def LeftOpen {
        doc /* A choice left to the implementation and the limit on that choice. */
        attribute what : String;
    }

    metadata def CoderChoice {
        doc /* An implementation choice the principal may review. */
        attribute what : String;
    }

    metadata def DesignGoal {
        doc /* A performance goal with a reference or budget, a measure and a verification
               case. Only a need may require it. */
    }
}
