package WstxIgnoreLists {
    private import WstxRankingPart::RankingService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-042-02'> 'The ignore list' {
        subject ranking : RankingService;
        doc /* When the operator or an agent puts an entry on the ignore list, takes one off
             or clears the list, ranking MUST change the list as asked and answer with the
             list as it then holds it, holding that one list for the StationRun.
             An entry is a callsign or a pattern (WstxRankingControl::CallsignEntry).
             The list is held by ranking for the StationRun: it is not saved, it is empty at
             station start, and it applies on every band; a change of the station's band
             leaves it as it is.
             An IgnoreCommand with ignore true puts its entry at the end; an entry that is
             listed is taken off first. With RankingLimits::ignoreListMax entries listed, one
             for an entry that is not among them is refused with ignoreListFull. With ignore
             false it takes its entry off; one that is not listed changes nothing.
             ClearIgnoreList takes every entry off.
             IgnoreCommand, ClearIgnoreList and ReadRankingLists are answered by
             RankingStatus that names them, a refusal by RankingRefused. After each
             IgnoreCommand or ClearIgnoreList that changes the list, ranking also gives
             RankingStatus via control unasked, without a request. */
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-042-002'> 'Entries put on and taken off' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def IgnoreTrigger {
            enum ignoreOn; enum ignoreAgain; enum ignoreOff; enum ignoreOffUnlisted;
            enum clear; enum read;
        }
        in trigger : IgnoreTrigger default IgnoreTrigger::ignoreOn {
            ref ignore :> ranking.control.ignore; ref clearList :> ranking.control.clearIgnore;
            ref readList :> ranking.control.readRankingLists; }
        objective { verify 'CL-042-02'; }
    }

    requirement <'CL-042-09'> 'An ignored OtherStation ranked by no OperatingStrategy' {
        subject ranking : RankingService;
        doc /* In each evaluation it makes, ranking MUST give no rank to an OtherStation whose
             callsign an entry of the ignore list (CL-042-02) matches.
             An entry matches a callsign when it matches the whole callsign: "*" stands for any
             run of characters, also for none, wherever and as often as it occurs; "?" for
             exactly one character; every other character for itself.
             An OtherStation that an entry matches is ignored whatever OperatingStrategy or
             contest ranking ranks by and whatever its filter and order say: its RankingResult
             has no rank and is not grey, also when it calls the shack's callsign, and it stands
             among the RankingResults without a rank.
             Its why is the callsign and WhyText::ignored, and for a pattern the callsign,
             WhyText::ignoredBy, the entry and close. The entry that is the callsign itself is
             named before a pattern, and of several patterns the first in the order of
             callsigns of WstxValueOrder::'CL-097-03'. */
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-042-008'> 'The OtherStations an entry matches' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def EntryForm {
            enum exactCallsign; enum starPattern; enum questionPattern; enum exactAndPattern;
            enum twoPatterns;
        }
        enum def IgnoredOtherStation { enum plain; enum callsOwnCallsign; enum greyCQ; }
        in form : EntryForm default EntryForm::exactCallsign {
            ref varies :> ranking.control.ignore;
        }
        in otherStation : IgnoredOtherStation default IgnoredOtherStation::plain {
            ref varies :> ranking.decodedMessages.decodedMessage; }
        objective { verify 'CL-042-09'; }
    }
}
