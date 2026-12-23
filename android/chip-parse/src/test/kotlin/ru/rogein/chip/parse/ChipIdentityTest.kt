package ru.rogein.chip.parse

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class ChipIdentityTest {
    @Test
    fun normalizeStripsSeparators() {
        assertEquals("04AABB", normalizeChipUid("04:aa:bb"))
        assertEquals("04AABB", normalizeChipUid(" 04-AA BB "))
        assertEquals("", normalizeChipUid("  "))
    }

    @Test
    fun sameUidSameCourseIsReread() {
        val existing = listOf(ref("q1", "04:AA", 10, "6ч"))
        assertEquals(
            FinishEnqueueKind.SameChip,
            classifyFinishEnqueue("04AA", 10, "6ч", existing),
        )
    }

    @Test
    fun sameUidOtherLogicalIsFreshNotOverwrite() {
        // Тот же физический чип выдали другому участнику — новый финиш, не перезапись №1.
        val existing = listOf(ref("q1", "04AA", 1, "D1"))
        assertEquals(
            FinishEnqueueKind.Fresh,
            classifyFinishEnqueue("04AA", 2, "D1", existing),
        )
    }

    @Test
    fun sameUidOtherCourseIsFresh() {
        val existing = listOf(ref("q1", "04AA", 10, "6ч"))
        assertEquals(
            FinishEnqueueKind.Fresh,
            classifyFinishEnqueue("04AA", 10, "8ч", existing),
        )
    }

    @Test
    fun otherUidSameNumberKept() {
        val existing = listOf(ref("q1", "04AA", 10, "6ч"))
        assertEquals(
            FinishEnqueueKind.OtherChipSameNumber,
            classifyFinishEnqueue("04BB", 10, "6ч", existing),
        )
    }

    @Test
    fun blankUidFallsBackToNumber() {
        val existing = listOf(ref("q1", "", 10, "6ч"))
        assertEquals(
            FinishEnqueueKind.SameChip,
            classifyFinishEnqueue("", 10, "6ч", existing),
        )
    }

    @Test
    fun conflictIdsForTwoPhysicalChips() {
        val ids = numberConflictIds(
            listOf(
                ref("a", "04AA", 10, "6ч"),
                ref("b", "04BB", 10, "6ч"),
                ref("c", "04CC", 11, "6ч"),
            ),
        )
        assertEquals(setOf("a", "b"), ids)
    }

    @Test
    fun conflictIdsForKeepBothSameChip() {
        val ids = numberConflictIds(
            listOf(
                ref("a", "04AA", 10, "6ч"),
                ref("b", "04AA", 10, "6ч"),
            ),
        )
        assertEquals(setOf("a", "b"), ids)
    }

    @Test
    fun sameChipTwoCoursesIsNotConflict() {
        val ids = numberConflictIds(
            listOf(
                ref("a", "04AA", 10, "спринт"),
                ref("b", "04AA", 10, "лес"),
            ),
        )
        assertTrue(ids.isEmpty())
    }

    @Test
    fun otherChipOtherCourseIsNotConflict() {
        val ids = numberConflictIds(
            listOf(
                ref("a", "04AA", 10, "спринт"),
                ref("b", "04BB", 10, "лес"),
            ),
        )
        assertTrue(ids.isEmpty())
    }

    @Test
    fun otherUidOtherCourseIsFresh() {
        val existing = listOf(ref("q1", "04AA", 10, "спринт"))
        assertEquals(
            FinishEnqueueKind.Fresh,
            classifyFinishEnqueue("04BB", 10, "лес", existing),
        )
    }

    @Test
    fun issueWarnsWhenNumberBoundToOtherChip() {
        val info = classifyIssueUid(
            10,
            "04BB",
            listOf(IssuedChipRef(10, issued = true, issuedUid = "04:AA")),
        )
        assertEquals(IssueUidConflict.NumberBoundOtherChip, info.kind)
    }

    @Test
    fun issueWarnsWhenChipAlreadyIssuedAsOtherNumber() {
        val info = classifyIssueUid(
            11,
            "04AA",
            listOf(IssuedChipRef(10, issued = true, issuedUid = "04AA")),
        )
        assertEquals(IssueUidConflict.ChipBoundOtherNumber, info.kind)
        assertEquals(10, info.otherId)
    }

    @Test
    fun fillDialogUpdatesIssuedCourseWhenChipAlreadyIssued() {
        assertEquals("D2", issuedCourseUpdate(alreadyIssued = true, issuedCourse = "D1", chosenCourse = "D2"))
        assertNull(issuedCourseUpdate(alreadyIssued = true, issuedCourse = "D1", chosenCourse = "d1"))
        assertNull(issuedCourseUpdate(alreadyIssued = true, issuedCourse = "D1", chosenCourse = "  "))
        assertNull(issuedCourseUpdate(alreadyIssued = false, issuedCourse = "", chosenCourse = "D2"))
    }

    @Test
    fun finishedHolderDoesNotBlockReissue() {
        val info = classifyIssueUid(
            11,
            "04AA",
            listOf(IssuedChipRef(10, issued = true, issuedUid = "04AA", hasFinish = true)),
        )
        assertEquals(IssueUidConflict.None, info.kind)
    }

    @Test
    fun unfinishedHolderStillBlocksReissue() {
        val info = classifyIssueUid(
            11,
            "04AA",
            listOf(
                IssuedChipRef(10, issued = true, issuedUid = "04AA", hasFinish = true),
                IssuedChipRef(12, issued = true, issuedUid = "04:AA", hasFinish = false),
            ),
        )
        assertEquals(IssueUidConflict.ChipBoundOtherNumber, info.kind)
        assertEquals(12, info.otherId)
    }

    @Test
    fun issueSameChipIsOk() {
        val info = classifyIssueUid(
            10,
            "04AA",
            listOf(IssuedChipRef(10, issued = true, issuedUid = "04:AA")),
        )
        assertEquals(IssueUidConflict.None, info.kind)
    }

    @Test
    fun canChangeNumberWhenDuplicatedOrUidMismatch() {
        assertTrue(canChangeFinishNumber(10, "04BB", 2, "04AA"))
        assertTrue(canChangeFinishNumber(10, "04BB", 1, "04AA"))
        assertFalse(canChangeFinishNumber(10, "04AA", 1, "04AA"))
        assertFalse(canChangeFinishNumber(10, "04AA", 1, ""))
        assertTrue(canChangeFinishNumber(null, "04AA", 1, "04AA"))
    }

    @Test
    fun finishNeedsIdentityWhenNumberMissingOrUnknown() {
        val protocol = setOf(1, 12)
        assertTrue(finishNeedsIdentityPrompt(null, protocol))
        assertTrue(finishNeedsIdentityPrompt(0, protocol))
        assertTrue(finishNeedsIdentityPrompt(99, protocol))
        assertFalse(finishNeedsIdentityPrompt(12, protocol))
    }

    @Test
    fun startIdFollowsChipNumberWhenBibDiffers() {
        val people = listOf(12 to 18428, 13 to 13)
        assertEquals(12, startIdForChipNumber(18428, people))
        assertEquals(13, startIdForChipNumber(13, people))
        assertEquals(null, startIdForChipNumber(12, people))
        assertEquals(null, startIdForChipNumber(null, people))
    }

    @Test
    fun assignedCourseFollowsQueueIdNotTheWholeBib() {
        val corrections = listOf(
            AssignCourseCorrection(10, fromCourse = "спринт", toCourse = "лес", queueId = "q-forest"),
            AssignCourseCorrection(10, fromCourse = "спринт", toCourse = "спринт-2", queueId = "q-sprint"),
        )
        assertEquals(
            "лес",
            effectiveAssignedCourse("q-forest", 10, "спринт", corrections),
        )
        assertEquals(
            "спринт-2",
            effectiveAssignedCourse("q-sprint", 10, "спринт", corrections),
        )
        assertEquals(
            "",
            effectiveAssignedCourse("q-other", 10, "спринт", corrections),
        )
    }

    @Test
    fun legacyAssignWithoutQueueIdOnlyHitsMatchingFromCourse() {
        val corrections = listOf(
            AssignCourseCorrection(10, fromCourse = "спринт", toCourse = "лес", queueId = ""),
        )
        assertEquals("лес", effectiveAssignedCourse("q1", 10, "спринт", corrections))
        assertEquals("лес", effectiveAssignedCourse("q2", 10, "лес", corrections))
        assertEquals("", effectiveAssignedCourse("q3", 10, "длинная", corrections))
    }

    private fun ref(id: String, uid: String, logicalId: Int, course: String) =
        FinishQueueRef(id, uid, logicalId, course)
}
