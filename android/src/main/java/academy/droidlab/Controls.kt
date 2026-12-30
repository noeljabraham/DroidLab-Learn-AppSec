package academy.droidlab

// Reference solutions for the defensive Kotlin workbook.
object Controls {
    fun acceptsQuantity(input: String, stock: Int): Boolean {
        val quantity = input.toIntOrNull() ?: return false
        return quantity in 1..stock
    }

    fun acceptsSession(now: Long, expiresAt: Long) = now < expiresAt

    fun publicPreview(locked: Boolean, message: String) =
        if (locked) "New message" else message

    fun diagnostic(status: Int) = "status=$status"

    fun releaseReady(debuggable: Boolean, allowsCleartext: Boolean) =
        !debuggable && !allowsCleartext
}
