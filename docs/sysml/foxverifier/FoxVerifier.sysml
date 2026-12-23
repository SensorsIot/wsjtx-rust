package WsjtRustFoxVerifier {
    doc /* The Fox verifier. */
    private import WsjtRustQSO::FoxVerificationPort;

    part def FoxVerifier {
        port foxVerificationPort : ~FoxVerificationPort;
    }
}
