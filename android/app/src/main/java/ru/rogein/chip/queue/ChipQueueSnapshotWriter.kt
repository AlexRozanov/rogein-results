package ru.rogein.chip.queue

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import ru.rogein.chip.parse.isDnfUid

/**
 * Полная копия очереди рядом со start-pack.json: каталог приложения и Download/rogein.
 * Очередь в Room не очищается.
 */
class ChipQueueSnapshotWriter(private val context: Context) {
    fun write(items: List<QueuedChipEntity>, slug: String = ""): List<String> =
        RogeinDownloadJson.write(context, FILE_NAME, toJson(items, slug))

    private fun toJson(items: List<QueuedChipEntity>, slug: String): String {
        val array = JSONArray()
        for (item in items) {
            val punches = try {
                JSONArray(item.punchesJson)
            } catch (_: Exception) {
                JSONArray()
            }
            val dnf = isDnfUid(item.uid)
            if (punches.length() == 0 && !dnf) continue
            array.put(
                JSONObject()
                    .put("id", item.id)
                    .put("uid", item.uid)
                    .put("logicalId", item.logicalId ?: JSONObject.NULL)
                    .put("name", item.personName)
                    .put("courseName", item.courseName)
                    .put("clearedAt", item.clearedAt ?: JSONObject.NULL)
                    .put("punches", punches)
                    .put("dnf", dnf)
                    .put("punchingSystem", item.punchingSystem.ifBlank { "sfr" })
                    .put(
                        "chipNumber",
                        item.chipNumber.takeIf { it > 0 } ?: JSONObject.NULL,
                    ),
            )
        }
        val root = JSONObject().put("items", array)
        val trimmed = slug.trim()
        if (trimmed.isNotEmpty()) {
            root.put("slug", trimmed)
        }
        return root.toString()
    }

    companion object {
        const val FILE_NAME = "chip-queue.json"
    }
}

class SnapshotWriteException(message: String) : Exception(message)
