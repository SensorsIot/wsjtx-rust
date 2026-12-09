package WstxOperatorInteraction {
    private import ScalarValues::Integer;
    private import WstxTerms::Status;
    private import WstxTerms::Directive;
    private import WstxOperatingScreen::ScreenRegion;

    doc /* The operator and a browser window of the station. */

    port def OperatorInteractionPort {
        doc /* Written from the browser's side; the operator uses the conjugate. */
        out item screen : Screen;
        in item input : OperatorInput;
        in item window : Window;
    }
    item def Screen :> Status {
        doc /* What the window shows: the regions of ScreenRegion with the sounds and
             notifications of WstxSettings::'CL-042-07' and 'CL-042-08'. */
        attribute regions : ScreenRegion[1..*] ordered;
    }
    item def Window :> Status {
        doc /* The window the page runs in, as the browser gives it whenever it changes. */
        attribute widthPx : Integer { doc /* Its width. */ }
        attribute heightPx : Integer { doc /* Its height. */ }
    }
    item def OperatorInput :> Directive {
        doc /* What the operator does: a pointer action, a key or a touch on a control or a
             region; InputRule (WstxOperatingScreen::'CL-010-08') says what each does. */
        attribute way : InputWay;
    }
    enum def InputWay {
        doc /* The way of an input. */
        enum pointer;
        enum keyboard;
        enum touch;
    }
    interface def OperatorInteraction {
        doc /* The operator works the station through a browser window. */
        end browserClient : OperatorInteractionPort;
        end operator : ~OperatorInteractionPort;
    }
}
