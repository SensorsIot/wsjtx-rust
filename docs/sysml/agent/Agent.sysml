package WsjtRustAgent {
    doc /* The agent of the shack. */
    private import WsjtRustUI::UIPort;

    part def ShackAgent {
        port uiPort : ~UIPort;
    }
}
