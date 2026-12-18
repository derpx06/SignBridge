package com.whispr.core.dictation

import org.junit.Assert.assertEquals
import org.junit.Test

/** Mirrors the tests in engine/src/grammar.rs plus the layout rules. */
class GrammarTest {
    @Test fun fixesAgreementTenseAndContractions() {
        val cases = listOf(
            "Tomorrow we meets at 10 in the room." to "Tomorrow we meet at 10 in the room.",
            "Please let me know if you has any question." to "Please let me know if you have any question.",
            "Yesterday, I go to the doctor and he tell me to rest." to "Yesterday, I went to the doctor and he told me to rest.",
            "My battery drains fast and it overheat sometimes." to "My battery drains fast and it overheats sometimes.",
            "He don't know. i dont care" to "He doesn't know. I don't care",
            "Their is a problem." to "There is a problem.",
            "If I would have known earlier, I will have told you." to "If I had known earlier, I would have told you.",
            "The customers is upset and we discuss about it." to "The customers are upset and we discuss it.",
            "The status is green, the news was good." to "The status is green, the news was good.",
            "I seen the email." to "I saw the email.",
            "The meeting is at 3:30pm or 10am." to "The meeting is at 3:30 p.m. or 10 a.m.",
            "Meet at 5pm." to "Meet at 5 p.m.",
            "Their going to the store, and me and him was late." to "They're going to the store, and he and I were late.",
            "Their meeting is at noon." to "Their meeting is at noon.",
            "It is from like a like a college, yeah, and I like, really it." to "It is from like a college, and I like, really it.",
            "We did it, you know, and then, I mean, left." to "We did it, and then, left.",
        )
        for ((i, o) in cases) assertEquals(i, o, Grammar.polish(i))
    }

    @Test fun leavesCorrectTextAlone() {
        for (s in listOf("Did he have the file?", "Let it go.", "She said we need it, and it works.", "I think we should go.", "If I were you, I would go.", "Make it work.", "They have the keys.", "I will tell him tomorrow."))
            assertEquals(s, Grammar.polish(s))
    }

    @Test fun capitalisesSentencesAndListItems() {
        assertEquals("Hello there. I am here", Grammar.capitalise("hello there. i am here"))
        assertEquals("The list:\n- Milk\n1. Eggs", Grammar.capitalise("the list:\n- milk\n1. eggs"))
    }

    private val none = Dictionary(emptyList())
    private fun run(s: String) = Pipeline.process(s, none).text

    @Test fun spokenNumbersAndTimesThroughThePipeline() {
        assertEquals("The total is $12,500.", run("the total is twelve thousand five hundred dollars"))
        assertEquals("Meet me at 2:30 p.m.", run("meet me at two thirty pm"))
        assertEquals("Can you do 10 a.m. tomorrow?", run("can you do ten a m tomorrow"))
    }

    @Test fun pipelineCleansFillersAndGrammarTogether() {
        assertEquals("So the report is ready and he and I were late.", run("um so the the report is ready and me and him was late"))
        assertEquals("They're going to the store.", run("their going to the store"))
    }

    @Test fun enumerationBecomesNumberedList() {
        assertEquals("Today I need to:\n1. Fix the bug\n2. Update the docs\n3. Ship it", run("today i need to first fix the bug second update the docs third ship it"))
        assertEquals("Action items:\n1. Update the doc\n2. Email the team\n3. Book the room", run("action items one update the doc two email the team three book the room"))
    }

    @Test fun explicitListRequestBecomesBullets() {
        assertEquals("- Milk\n- Eggs\n- Bread", run("milk, eggs and bread as a list"))
    }

    @Test fun dictatedEmailGetsEmailLayout() {
        assertEquals(
            "Dear Maria,\n\nI wanted to confirm the meeting on Thursday afternoon and share the agenda.\n\nRegards,\nJohn",
            run("dear maria i wanted to confirm the meeting on thursday afternoon and share the agenda regards john"),
        )
    }

    @Test fun spokenBreaksStillWork() {
        assertEquals("One\n\nTwo", run("one new paragraph two"))
    }
}
