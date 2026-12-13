package WstxFoxVerifier {
    doc /* The Fox verifier. */
    private import WstxQSO::FoxVerificationPort;

    part def FoxVerifier {
        port foxVerificationPort : ~FoxVerificationPort;
    }
}
