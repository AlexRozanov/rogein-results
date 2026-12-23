package ru.rogein.chip.parse

import org.json.JSONArray
import org.json.JSONObject

data class StartProtocolSnapshotPerson(
    val id: Int,
    val name: String = "",
    val format: String = "",
    val gender: String = "",
    val birthDate: String = "",
    val teamId: Int = 0,
    val origin: String = "",
    val chipNumber: Int = 0,
)

fun buildStartProtocolSnapshotJson(
    people: List<StartProtocolSnapshotPerson>,
    slug: String = "",
): String {
    val array = JSONArray()
    for (person in people.sortedBy { it.id }) {
        if (person.id <= 0) continue
        array.put(
            JSONObject()
                .put("id", person.id)
                .put("name", person.name)
                .put("format", person.format)
                .put("gender", person.gender)
                .put("birthDate", person.birthDate)
                .put("teamId", if (person.teamId > 0) person.teamId else JSONObject.NULL)
                .put("origin", person.origin)
                .put("chipNumber", resolvedChipNumber(person.id, person.chipNumber)),
        )
    }
    val root = JSONObject().put("people", array)
    val trimmed = slug.trim()
    if (trimmed.isNotEmpty()) {
        root.put("slug", trimmed)
    }
    return root.toString()
}
