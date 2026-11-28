package com.c3tv.app

import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.Looper
import com.kodastream.app.MainActivity
import com.kodastream.app.data.AppPrefs
import com.kodastream.app.data.EpisodeQueue
import com.kodastream.app.data.EpisodeQueues
import com.kodastream.app.data.HistoryStore
import com.kodastream.app.data.LibraryStore
import com.kodastream.app.data.NavArgs
import com.kodastream.app.data.PlayerArgs
import com.kodastream.app.engine.AppBootstrap
import com.kodastream.app.engine.Engine
import com.kodastream.app.engine.readableMessage
import com.kodastream.app.ui.player.PlayerActivity
import com.lagradost.cloudstream3.AnimeLoadResponse
import com.lagradost.cloudstream3.DubStatus
import com.lagradost.cloudstream3.Episode
import com.lagradost.cloudstream3.LiveStreamLoadResponse
import com.lagradost.cloudstream3.LoadResponse
import com.lagradost.cloudstream3.MovieLoadResponse
import com.lagradost.cloudstream3.SearchResponse
import com.lagradost.cloudstream3.TvSeriesLoadResponse
import com.lagradost.cloudstream3.plugins.PluginManager
import com.lagradost.cloudstream3.plugins.RepositoryData
import com.lagradost.cloudstream3.plugins.RepositoryManager
import com.lagradost.cloudstream3.plugins.SitePlugin
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.coroutines.flow.first
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.ConcurrentHashMap

/**
 * The only door between the Rust/Slint TV shell and the Kotlin engine.
 *
 * One JNI entry point, [call], takes a JSON request and returns UTF-8 JSON:
 * `{"ok":true,"data":...}` or `{"ok":false,"error":"..."}`. Rust calls it from
 * a worker thread, so blocking here never touches the UI thread.
 */
object Bridge {
    @Volatile private var appContext: Context? = null

    /** Loaded responses, so opening the player does not load the details page twice. */
    private val cache = ConcurrentHashMap<String, LoadResponse>()

    /** Called by TvActivity before the native library starts. */
    @JvmStatic
    fun init(context: Context) {
        val app = context.applicationContext
        appContext = app
        AppBootstrap.start(app)
    }

    /** The Rust shell calls this when it cannot start, so the app stays usable. */
    @JvmStatic
    fun launchMain() {
        val ctx = appContext ?: return
        Handler(Looper.getMainLooper()).post {
            ctx.startActivity(
                Intent(ctx, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
        }
    }

    @JvmStatic
    fun call(request: String): ByteArray = try {
        val obj = JSONObject(request)
        val method = obj.optString("method")
        val data = runBlocking {
            ensureReady()
            when (method) {
                "providers" -> providers()
                "home" -> home()
                "search" -> search(obj.optString("query"))
                "load" -> load(obj.getString("provider"), obj.getString("url"))
                "openPlayer" -> openPlayer(
                    obj.getString("provider"),
                    obj.getString("url"),
                    obj.optInt("episode", -1),
                )
                "openPlayerHistory" -> openPlayerHistory(obj)
                "history" -> history()
                "favorites" -> favorites()
                "toggleFavorite" -> toggleFavorite(obj)
                "sources" -> sources()
                "addRepository" -> addRepository(obj.getString("url"))
                "removeRepository" -> removeRepository(obj.getString("url"))
                "repoPlugins" -> repoPlugins(obj.getString("url"))
                "install" -> install(obj.getString("repo"), obj.getString("internal"))
                "uninstall" -> uninstall(obj.getString("internal"))
                "updateAll" -> updateAll()
                "reloadExtensions" -> reloadExtensions()
                "version" -> version()
                "setLanguage" -> setLanguage(obj.getString("tag"))
                else -> throw IllegalArgumentException("Unknown method: $method")
            }
        }
        ok(data)
    } catch (t: Throwable) {
        fail(t.readableMessage())
    }

    private fun ok(data: Any?): ByteArray =
        JSONObject().put("ok", true).put("data", data ?: JSONObject.NULL)
            .toString().toByteArray(Charsets.UTF_8)

    private fun fail(message: String): ByteArray =
        JSONObject().put("ok", false).put("error", message)
            .toString().toByteArray(Charsets.UTF_8)

    private fun context(): Context = appContext ?: error("Bridge not initialized")

    /** Extensions load asynchronously at startup; the first engine call waits for them. */
    private suspend fun ensureReady() {
        withTimeoutOrNull(30_000) {
            PluginManager.startupDone.first { it }
        }
    }

    // ---------------------------------------------------------------- engine

    private fun providers(): JSONArray = JSONArray(
        Engine.providers().map {
            JSONObject().put("name", it.name).put("home", it.hasMainPage)
        },
    )

    /**
     * All home pages of all home providers, grouped as sections. Concurrency is
     * capped so a dozen extensions do not open a hundred connections at once.
     */
    private suspend fun home(): JSONObject {
        val apis = Engine.homeProviders()
        val perProvider = arrayOfNulls<List<JSONObject>>(apis.size)
        withTimeoutOrNull(40_000) {
            coroutineScope {
                val gate = Semaphore(3)
                apis.mapIndexed { index, api ->
                    async {
                        gate.withPermit {
                            val sections = mutableListOf<JSONObject>()
                            for (page in api.mainPage) {
                                Engine.mainPage(api, page).onSuccess { result ->
                                    result.lists.forEach { list ->
                                        if (list.list.isNotEmpty()) {
                                            sections.add(section(api.name, list.name, list.list))
                                        }
                                    }
                                }
                            }
                            perProvider[index] = sections
                        }
                    }
                }.awaitAll()
            }
        }
        return JSONObject()
            .put("providers", apis.size)
            .put("sections", JSONArray(perProvider.filterNotNull().flatten()))
    }

    private suspend fun search(query: String): JSONObject {
        if (query.isBlank()) return JSONObject().put("sections", JSONArray())
        val apis = Engine.providers()
        val perProvider = arrayOfNulls<List<JSONObject>>(apis.size)
        withTimeoutOrNull(25_000) {
            coroutineScope {
                val gate = Semaphore(4)
                apis.mapIndexed { index, api ->
                    async {
                        gate.withPermit {
                            Engine.search(api, query).onSuccess { result ->
                                if (result.items.isNotEmpty()) {
                                    perProvider[index] = listOf(section(api.name, null, result.items))
                                }
                            }
                        }
                    }
                }.awaitAll()
            }
        }
        return JSONObject().put("sections", JSONArray(perProvider.filterNotNull().flatten()))
    }

    private fun section(provider: String, name: String?, items: List<SearchResponse>): JSONObject =
        JSONObject()
            .put("provider", provider)
            .put("title", name ?: "")
            .put("items", JSONArray(items.map(::itemJson)))

    private fun itemJson(item: SearchResponse): JSONObject = JSONObject()
        .put("title", item.name)
        .put("url", item.url)
        .put("provider", item.apiName.ifBlank { "" })
        .put("posterUrl", item.posterUrl ?: JSONObject.NULL)
        .put("type", item.type?.name ?: "")
        .put("score", item.score?.toFloat(10)?.toDouble() ?: JSONObject.NULL)

    private suspend fun load(provider: String, url: String): JSONObject {
        val api = Engine.provider(provider) ?: error("Provider \"$provider\" is not loaded")
        val response = Engine.load(api, url).getOrThrow()
        cache["$provider|$url"] = response
        return loadJson(response)
    }

    private fun loadJson(response: LoadResponse): JSONObject {
        val item = JSONObject()
            .put("title", response.name)
            .put("url", response.url)
            .put("provider", response.apiName)
            .put("posterUrl", response.posterUrl ?: JSONObject.NULL)
            .put("type", response.type.name)
            .put("year", response.year ?: JSONObject.NULL)
            .put("score", response.score?.toFloat(10)?.toDouble() ?: JSONObject.NULL)
            .put("plot", response.plot ?: "")
            .put("favorite", LibraryStore.isFavorite(context(), response.apiName, response.url))

        val queue = queueFor(response)
        val episodes = JSONArray(
            queue?.episodes.orEmpty().map { ep ->
                JSONObject()
                    .put("season", ep.season ?: JSONObject.NULL)
                    .put("number", ep.number)
                    .put("name", ep.name ?: "")
                    .put("data", ep.data)
                    .put("index", ep.index)
            },
        )

        val recommendations = JSONArray(
            response.recommendations.orEmpty().take(20).map(::itemJson),
        )

        return JSONObject()
            .put("item", item)
            .put("isSeries", response is TvSeriesLoadResponse || response is AnimeLoadResponse)
            .put("directData", directDataOf(response) ?: JSONObject.NULL)
            .put("episodes", episodes)
            .put("dub", dubOf(response) ?: JSONObject.NULL)
            .put("recommendations", recommendations)
    }

    private fun queueFor(response: LoadResponse): EpisodeQueue? {
        val (episodes, _) = episodesOf(response)
        if (episodes.isEmpty()) return null
        return EpisodeQueues.build(
            apiName = response.apiName,
            url = response.url,
            title = response.name,
            posterUrl = response.posterUrl,
            posterHeaders = response.posterHeaders,
            type = typeOf(response),
            episodes = episodes,
        )
    }

    private fun episodesOf(response: LoadResponse): Pair<List<Episode>, DubStatus?> = when (response) {
        is AnimeLoadResponse -> {
            val dubs = response.episodes.filterValues { it.isNotEmpty() }
            val chosen = dubs.entries.firstOrNull { it.key == DubStatus.Subbed }
                ?: dubs.entries.firstOrNull()
            (chosen?.value ?: emptyList()) to chosen?.key
        }
        is TvSeriesLoadResponse -> response.episodes to null
        else -> emptyList<Episode>() to null
    }

    private fun dubOf(response: LoadResponse): String? = when (response) {
        is AnimeLoadResponse -> episodesOf(response).second?.name
        else -> null
    }

    private fun typeOf(response: LoadResponse): String = when (response) {
        is AnimeLoadResponse -> "anime"
        is TvSeriesLoadResponse -> "series"
        else -> "movie"
    }

    private fun directDataOf(response: LoadResponse): String? = when (response) {
        is MovieLoadResponse -> response.dataUrl
        is LiveStreamLoadResponse -> response.dataUrl
        else -> null
    }

    // ---------------------------------------------------------------- player

    private suspend fun openPlayer(provider: String, url: String, episode: Int): JSONObject {
        val key = "$provider|$url"
        val response = cache[key] ?: run {
            val api = Engine.provider(provider) ?: error("Provider \"$provider\" is not loaded")
            Engine.load(api, url).getOrThrow().also { cache[key] = it }
        }
        val queue = queueFor(response)
        val ep = if (episode >= 0) queue?.episodes?.getOrNull(episode) else null
        val data = ep?.data ?: directDataOf(response) ?: error("Nothing to play here")
        val subtitle = ep?.let { epLabel(it.season, it.number, it.name) }
        val resumeKey = response.apiName + "|" + data

        val args = PlayerArgs(
            apiName = response.apiName,
            data = data,
            title = response.name,
            subtitle = subtitle,
            resumeKey = resumeKey,
            queue = if (ep != null) queue else null,
            loadResponse = response,
            history = HistoryStore.HistoryEntry(
                key = response.apiName + "|" + response.url,
                apiName = response.apiName,
                url = response.url,
                title = response.name,
                posterUrl = response.posterUrl,
                posterHeaders = response.posterHeaders,
                type = typeOf(response),
                season = ep?.season,
                episode = ep?.number,
                episodeTitle = ep?.name,
                data = data,
                subtitle = subtitle,
                resumeKey = resumeKey,
            ),
        )
        launchPlayer(args)
        return JSONObject().put("started", true)
    }

    private fun openPlayerHistory(obj: JSONObject): JSONObject {
        val provider = obj.getString("provider")
        val url = obj.getString("url")
        val title = obj.getString("title")
        val resumeKey = obj.getString("resumeKey")
        val data = obj.getString("data")
        val subtitle = obj.optString("subtitle").takeIf { it.isNotBlank() }
        val entry = HistoryStore.HistoryEntry(
            key = provider + "|" + url,
            apiName = provider,
            url = url,
            title = title,
            posterUrl = obj.optString("posterUrl").takeIf { it.isNotBlank() },
            type = obj.optString("type", "movie"),
            season = obj.optIntOrNull("season"),
            episode = obj.optIntOrNull("episode"),
            episodeTitle = obj.optString("episodeTitle").takeIf { it.isNotBlank() },
            data = data,
            subtitle = subtitle,
            resumeKey = resumeKey,
        )
        val args = PlayerArgs(
            apiName = provider,
            data = data,
            title = title,
            subtitle = subtitle,
            resumeKey = resumeKey,
            history = entry,
        )
        launchPlayer(args)
        return JSONObject().put("started", true)
    }

    private fun JSONObject.optIntOrNull(key: String): Int? =
        if (has(key) && !isNull(key)) optInt(key) else null

    private fun epLabel(season: Int?, number: Int, name: String?): String {
        val base = if (season != null) "S$season E$number" else "Episode $number"
        return if (name.isNullOrBlank()) base else "$base • $name"
    }

    private fun launchPlayer(args: PlayerArgs) {
        val id = NavArgs.put(args)
        val ctx = context()
        Handler(Looper.getMainLooper()).post {
            ctx.startActivity(
                PlayerActivity.newIntent(ctx, id)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
        }
    }

    // ---------------------------------------------------------------- library

    private fun history(): JSONObject {
        val entries = JSONArray(
            HistoryStore.current(context()).map { entry ->
                JSONObject()
                    .put("provider", entry.apiName)
                    .put("url", entry.url)
                    .put("title", entry.title)
                    .put("posterUrl", entry.posterUrl ?: JSONObject.NULL)
                    .put("type", entry.type)
                    .put("season", entry.season ?: JSONObject.NULL)
                    .put("episode", entry.episode ?: JSONObject.NULL)
                    .put("episodeTitle", entry.episodeTitle ?: JSONObject.NULL)
                    .put("data", entry.data)
                    .put("subtitle", entry.subtitle ?: JSONObject.NULL)
                    .put("resumeKey", entry.resumeKey)
                    .put("positionMs", entry.positionMs)
                    .put("durationMs", entry.durationMs)
                    .put("lastWatchedAt", entry.lastWatchedAt)
                    .put("completed", entry.isComplete)
            },
        )
        return JSONObject().put("entries", entries)
    }

    private fun favorites(): JSONObject {
        val items = JSONArray(
            LibraryStore.favorites(context()).map { item ->
                JSONObject()
                    .put("provider", item.apiName)
                    .put("url", item.url)
                    .put("title", item.name)
                    .put("posterUrl", item.posterUrl ?: JSONObject.NULL)
                    .put("score", item.score10?.toDouble() ?: JSONObject.NULL)
            },
        )
        return JSONObject().put("items", items)
    }

    private fun toggleFavorite(obj: JSONObject): JSONObject {
        val provider = obj.getString("provider")
        val url = obj.getString("url")
        val title = obj.getString("title")
        val ctx = context()
        val item = LibraryStore.LibraryItem(
            apiName = provider,
            url = url,
            name = title,
            addedAt = System.currentTimeMillis(),
        )
        val favorite = LibraryStore.toggleFavorite(ctx, item)
        return JSONObject().put("favorite", favorite)
    }

    // ---------------------------------------------------------------- extensions

    private fun sources(): JSONObject {
        val ctx = context()
        val repos = JSONArray(
            PluginManager.getRepositories(ctx).map {
                JSONObject().put("name", it.name).put("url", it.url)
            },
        )
        val plugins = JSONArray(
            PluginManager.getInstalled(ctx).map {
                JSONObject()
                    .put("internalName", it.internalName)
                    .put("name", it.name)
                    .put("repoUrl", it.repoUrl)
                    .put("version", it.version)
            },
        )
        return JSONObject().put("repositories", repos).put("plugins", plugins)
    }

    private suspend fun addRepository(url: String): JSONObject {
        val parsed = RepositoryManager.parseRepository(url) ?: error("Invalid repository URL")
        PluginManager.addRepository(
            context(),
            RepositoryData(name = parsed.name, url = url, iconUrl = parsed.iconUrl),
        )
        return JSONObject().put("name", parsed.name)
    }

    private suspend fun removeRepository(url: String): JSONObject {
        val repo = PluginManager.getRepositories(context()).firstOrNull { it.url == url }
            ?: error("Repository not found")
        PluginManager.removeRepository(context(), repo)
        return JSONObject().put("removed", true)
    }

    private suspend fun repoPlugins(url: String): JSONObject {
        val repo = PluginManager.getRepositories(context()).firstOrNull { it.url == url }
            ?: error("Repository not found")
        val plugins = RepositoryManager.getRepoPlugins(repo) ?: error("Could not read repository")
        val installed = PluginManager.getInstalled(context())
            .filter { it.repoUrl == url }
            .map { it.internalName }
            .toSet()
        val array = JSONArray(
            plugins.map { plugin ->
                pluginJson(plugin).put("installed", plugin.internalName in installed)
            },
        )
        return JSONObject().put("name", repo.name).put("plugins", array)
    }

    private fun pluginJson(plugin: SitePlugin): JSONObject = JSONObject()
        .put("internalName", plugin.internalName)
        .put("name", plugin.name)
        .put("version", plugin.version)
        .put("language", plugin.language ?: "")
        .put("description", plugin.description ?: "")

    private suspend fun install(repoUrl: String, internalName: String): JSONObject {
        val repo = PluginManager.getRepositories(context()).firstOrNull { it.url == repoUrl }
            ?: error("Repository not found")
        val plugins = RepositoryManager.getRepoPlugins(repo) ?: error("Could not read repository")
        val site = plugins.firstOrNull { it.internalName == internalName }
            ?: error("Plugin not found")
        val failure = PluginManager.install(context(), repo, site)
        if (failure != null) error(failure)
        return JSONObject().put("installed", true)
    }

    private suspend fun uninstall(internalName: String): JSONObject {
        val plugin = PluginManager.getInstalled(context())
            .firstOrNull { it.internalName == internalName }
            ?: error("Plugin not installed")
        PluginManager.uninstall(context(), plugin)
        return JSONObject().put("uninstalled", true)
    }

    private suspend fun updateAll(): JSONObject =
        JSONObject().put("updated", PluginManager.updateAll(context()))

    private suspend fun reloadExtensions(): JSONObject {
        PluginManager.loadAllInstalled(context())
        return JSONObject().put("reloaded", true)
    }

    private fun version(): JSONObject {
        val ctx = context()
        val name = runCatching {
            ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName
        }.getOrNull() ?: "1.0.0"
        return JSONObject().put("name", "C3 TV").put("version", name)
    }

    private fun setLanguage(tag: String): JSONObject {
        AppPrefs.setAppLanguage(context(), tag)
        return JSONObject().put("language", tag)
    }
}
